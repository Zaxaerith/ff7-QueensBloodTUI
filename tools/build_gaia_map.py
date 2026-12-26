#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Generate assets/data/gaia_map.v1.json (Contract 6 v2) from local GaiaGIS mesh/POI data.

Pure Python 3 standard-library tool (zero third-party dependencies, zero hardcoded
local paths). Reads GaiaGIS geographic triangle mesh (`gaia-meta.json`,
`gaia-mesh.bin`, `gaia-poi.json`) supplied via `--gaia-workspace`, rasterizes all
`origin == 0` triangles onto a 480x240 lon/lat biome + elevation hillshade grid
conforming to QBT Contract 6 v2, compresses `rows_rle` and `shade_rows_rle`,
extracts the 10 Queen's Blood World Tour nodes and routes, and writes a compact
UTF-8 JSON catalog (`assets/data/gaia_map.v1.json`).
"""

import argparse
import array
import json
import math
import os
import struct
import sys
import zlib

SCHEMA_VERSION = 2
PROJECTION_SOURCE = "geographic-lonlat-wgs-style"
DEFAULT_WIDTH = 480
DEFAULT_HEIGHT = 240
LON_MIN = -180.0
LON_MAX = 180.0
LAT_MIN = -85.0
LAT_MAX = 85.0
DEFAULT_MERCATOR_MAX_LAT = 80.07152881489458

BIOME_LEGEND = {
    "~": "deep_sea",
    ".": "shallow_sea",
    "g": "grass",
    "f": "forest",
    "j": "jungle",
    "s": "swamp",
    "d": "desert",
    "c": "canyon",
    "m": "mountain",
    "i": "snow",
    "w": "wasteland",
    "b": "beach",
    "r": "river",
    "M": "midgar",
}

SHADE_LABELS = {
    "0": "shadow/valley",
    "1": "flat/neutral",
    "2": "sunlit/ridge",
    "3": "peak/crest",
}

SEA_TERRAIN_IDS = frozenset((3, 6, 15, 18, 26))
RIVER_TERRAIN_IDS = frozenset((4, 5, 11, 22))
DESERT_TERRAIN_IDS = frozenset((8, 24, 28))
MOUNTAIN_TERRAIN_IDS = frozenset((2, 12, 16, 20))
WASTELAND_TERRAIN_IDS = frozenset((9, 27))
SNOW_REGION_IDS = frozenset((11, 19))
COSMO_REGION_ID = 6

# Default geographic fallback coordinates used only when --fallback-png is used without gaia-poi.json.
FALLBACK_POI_COORDS = {
    "kalm": (66.19995, 3.27377),
    "junon": (26.98568, -35.93519),
    "fort-condor": (68.04281, -55.49453),
    "costa-del-sol": (-7.30021, -12.24896),
    "corel-desert": (-33.17708, -43.60190),
    "gongaga": (-40.93465, -63.68922),
    "cosmo-canyon": (-73.68652, -55.80288),
    "nibelheim": (-66.48356, -26.06044),
    "temple-of-the-ancients": (26.74316, -63.15858),
    "midgar": (44.52799, -8.54521),
}

# Fallback PNG RGB reference prototypes (pure stdlib color classification).
FALLBACK_BIOME_RGB = (
    ("~", (16, 48, 108)),
    ("~", (22, 68, 138)),
    ("g", (78, 138, 62)),
    ("f", (36, 92, 44)),
    ("j", (26, 112, 68)),
    ("s", (92, 104, 54)),
    ("d", (202, 172, 106)),
    ("c", (168, 92, 58)),
    ("m", (118, 106, 94)),
    ("i", (218, 228, 238)),
    ("w", (98, 94, 86)),
    ("b", (218, 204, 152)),
    ("r", (52, 136, 184)),
)


def configure_stdio():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    if hasattr(sys.stderr, "reconfigure"):
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")


def classify_gaia_biome(terrain_id, region_id, height_m):
    """Map GaiaGIS (terrain_id, region_id, height_m) to Contract 6 ASCII biome code."""
    if terrain_id in SEA_TERRAIN_IDS:
        return "~"
    if terrain_id in RIVER_TERRAIN_IDS:
        return "r"
    if terrain_id == 17:
        return "b"
    if terrain_id == 25:
        return "j"
    if terrain_id == 7:
        return "s"
    if terrain_id in DESERT_TERRAIN_IDS:
        return "d"
    if terrain_id == 27:
        return "w"
    if terrain_id == 10:
        return "i"
    if terrain_id == 19:
        return "c"
    if region_id == COSMO_REGION_ID and (
        terrain_id in MOUNTAIN_TERRAIN_IDS
        or terrain_id in WASTELAND_TERRAIN_IDS
        or terrain_id == 0
        or height_m >= 600.0
    ):
        return "c"
    if terrain_id == 1:
        return "f"
    if region_id in SNOW_REGION_IDS:
        if terrain_id in MOUNTAIN_TERRAIN_IDS and height_m >= 3800.0:
            return "m"
        return "i"
    if terrain_id in MOUNTAIN_TERRAIN_IDS:
        return "m"
    if terrain_id in WASTELAND_TERRAIN_IDS:
        return "w"
    if terrain_id == 0:
        return "g"
    # Remaining bridge/misc land terrains default to grass.
    return "g"


def encode_biome_rle(row):
    """Compact RLE for non-digit biome chars: run length omitted when 1, else <ch><N>."""
    if not row:
        return ""
    out = []
    cur = row[0]
    run = 1
    for ch in row[1:]:
        if ch == cur:
            run += 1
        else:
            out.append(cur if run == 1 else "{}{}".format(cur, run))
            cur = ch
            run = 1
    out.append(cur if run == 1 else "{}{}".format(cur, run))
    return "".join(out)


def decode_biome_rle(encoded):
    """Decode compact non-digit biome RLE string back into raw ASCII biome row."""
    out = []
    i = 0
    n = len(encoded)
    while i < n:
        ch = encoded[i]
        if ch.isdigit():
            raise ValueError("Unexpected digit '{}' at offset {} in biome RLE".format(ch, i))
        i += 1
        j = i
        while j < n and encoded[j].isdigit():
            j += 1
        count = 1 if j == i else int(encoded[i:j])
        out.append(ch * count)
        i = j
    return "".join(out)


def encode_shade_rle(row):
    """Unambiguous compact RLE for digit shade chars ('0'..'3'): space-separated <d>[<N>].

    Because shade values themselves are ASCII digits ('0'..'3'), separating runs by a
    single space guarantees 100% unambiguous parsing (e.g. '1480' or '1120 2 32 05')
    while preserving single-char omission of '1' and '<ch><N>' for N >= 2.
    """
    if not row:
        return ""
    tokens = []
    cur = row[0]
    run = 1
    for ch in row[1:]:
        if ch == cur:
            run += 1
        else:
            tokens.append(cur if run == 1 else "{}{}".format(cur, run))
            cur = ch
            run = 1
    tokens.append(cur if run == 1 else "{}{}".format(cur, run))
    return " ".join(tokens)


def decode_shade_rle(encoded):
    """Decode space-separated digit shade RLE string back into raw '0'..'3' row."""
    if not encoded:
        return ""
    out = []
    for tok in encoded.split(" "):
        if not tok:
            continue
        ch = tok[0]
        if ch not in SHADE_LABELS:
            raise ValueError("Invalid shade char {!r} in token {!r}".format(ch, tok))
        count = 1 if len(tok) == 1 else int(tok[1:])
        out.append(ch * count)
    return "".join(out)


def read_gaia_workspace(workspace_dir):
    """Load gaia-meta.json, gaia-poi.json, and raw gaia-mesh.bin from a read-only workspace."""
    meta_path = os.path.join(workspace_dir, "gaia-meta.json")
    mesh_path = os.path.join(workspace_dir, "gaia-mesh.bin")
    poi_path = os.path.join(workspace_dir, "gaia-poi.json")

    for path in (meta_path, mesh_path, poi_path):
        if not os.path.isfile(path):
            raise FileNotFoundError("Required GaiaGIS input file not found: {}".format(path))

    with open(meta_path, "r", encoding="utf-8") as fh:
        meta = json.load(fh)
    with open(poi_path, "r", encoding="utf-8") as fh:
        poi_data = json.load(fh)
    with open(mesh_path, "rb") as fh:
        mesh_bytes = fh.read()

    return meta, poi_data, mesh_bytes


def parse_gaia_mesh(meta, mesh_bytes):
    """Parse gaia-mesh.bin using pure standard-library struct and array."""
    if len(mesh_bytes) < 64:
        raise ValueError("gaia-mesh.bin too small ({} bytes)".format(len(mesh_bytes)))

    header = struct.unpack_from("<8sHH13I", mesh_bytes, 0)
    magic, version, header_size = header[0], header[1], header[2]
    if magic != b"GAIAWEB\0":
        raise ValueError("Invalid gaia-mesh.bin magic: {!r}".format(magic))
    if version != 1 or header_size != 64:
        raise ValueError(
            "Unsupported gaia-mesh.bin header: version={}, header_size={}".format(
                version, header_size
            )
        )

    # Binary header layout (<8sHH13I, 64 bytes):
    # [0]=magic, [1]=version, [2]=header_size, [3]=flags/reserved,
    # [4]=vertex_count, [5]=triangle_count, [6]=vertex_offset,
    # [7]=index_offset, [8]=attribute_offset, [9]=attribute_size, ...
    hdr_vertex_count = header[4]
    hdr_triangle_count = header[5]
    hdr_vertex_offset = header[6]
    hdr_index_offset = header[7]
    hdr_attr_offset = header[8]
    hdr_attr_size = header[9]

    offsets = meta.get("offsets", {})
    vertex_count = int(meta.get("vertex_count", hdr_vertex_count))
    triangle_count = int(meta.get("triangle_count", hdr_triangle_count))
    vertex_offset = int(offsets.get("vertices", hdr_vertex_offset))
    index_offset = int(offsets.get("indices", hdr_index_offset))
    attr_offset = int(offsets.get("attributes", hdr_attr_offset))
    if hdr_attr_size == 16:
        attr_size = hdr_attr_size
    elif triangle_count > 0 and (len(mesh_bytes) - attr_offset) == triangle_count * 16:
        attr_size = 16
    else:
        attr_size = hdr_attr_size

    if attr_size != 16:
        raise ValueError("Expected 16-byte triangle attributes, got {}".format(attr_size))

    vertex_bytes_len = vertex_count * 12
    index_bytes_len = triangle_count * 12
    attr_bytes_len = triangle_count * 16

    if vertex_offset + vertex_bytes_len > len(mesh_bytes):
        raise ValueError("gaia-mesh.bin truncated in vertex section")
    if index_offset + index_bytes_len > len(mesh_bytes):
        raise ValueError("gaia-mesh.bin truncated in index section")
    if attr_offset + attr_bytes_len > len(mesh_bytes):
        raise ValueError("gaia-mesh.bin truncated in attribute section")

    verts = array.array("f")
    verts.frombytes(mesh_bytes[vertex_offset : vertex_offset + vertex_bytes_len])
    indices = array.array("I")
    indices.frombytes(mesh_bytes[index_offset : index_offset + index_bytes_len])
    if sys.byteorder != "little":
        verts.byteswap()
        indices.byteswap()

    attrs = memoryview(mesh_bytes)[attr_offset : attr_offset + attr_bytes_len]
    return verts, indices, attrs, vertex_count, triangle_count


def rasterize_gaia_mesh(
    verts,
    indices,
    attrs,
    triangle_count,
    width,
    height,
    lon_min=LON_MIN,
    lon_max=LON_MAX,
    lat_min=LAT_MIN,
    lat_max=LAT_MAX,
):
    """Rasterize all origin==0 triangles onto a width x height biome + elevation grid."""
    total_cells = width * height
    grid = ["~"] * total_cells
    best_height = [-1.0e30] * total_cells
    best_is_land = [False] * total_cells

    dlon = (lon_max - lon_min) / float(width)
    dlat = (lat_max - lat_min) / float(height)
    inv_dlon = 1.0 / dlon
    inv_dlat = 1.0 / dlat

    eps = -1.0e-9
    ff7_tri_used = 0
    antimeridian_tris = 0

    for t in range(triangle_count):
        a_off = t * 16
        # Attributes layout: <BBHHHBBHBBH -> [0]=terrain_id, [1]=region_id, [5]=origin (byte +8)
        origin = attrs[a_off + 8]
        if origin != 0:
            continue
        ff7_tri_used += 1

        terrain_id = attrs[a_off]
        region_id = attrs[a_off + 1]

        i_off = t * 3
        v0 = indices[i_off] * 3
        v1 = indices[i_off + 1] * 3
        v2 = indices[i_off + 2] * 3

        x0 = verts[v0]
        y0 = verts[v0 + 1]
        z0 = verts[v0 + 2]

        x1 = verts[v1]
        y1 = verts[v1 + 1]
        z1 = verts[v1 + 2]

        x2 = verts[v2]
        y2 = verts[v2 + 1]
        z2 = verts[v2 + 2]

        min_x = x0 if x0 < x1 else x1
        if x2 < min_x:
            min_x = x2
        max_x = x0 if x0 > x1 else x1
        if x2 > max_x:
            max_x = x2

        # Handle antimeridian (+/-180 deg) crossing without stretching across the whole map.
        if max_x - min_x > 180.0:
            antimeridian_tris += 1
            if x0 < 0.0:
                x0 += 360.0
            if x1 < 0.0:
                x1 += 360.0
            if x2 < 0.0:
                x2 += 360.0
            min_x = x0 if x0 < x1 else x1
            if x2 < min_x:
                min_x = x2
            max_x = x0 if x0 > x1 else x1
            if x2 > max_x:
                max_x = x2
            if max_x - min_x > 180.0:
                continue

        min_y = y0 if y0 < y1 else y1
        if y2 < min_y:
            min_y = y2
        max_y = y0 if y0 > y1 else y1
        if y2 > max_y:
            max_y = y2

        if max_y < lat_min or min_y > lat_max:
            continue

        # Row 0 is lat_max (+85 N), row height-1 is lat_min (-85 S).
        r_start = int(math.ceil((lat_max - max_y) * inv_dlat - 0.5))
        r_end = int(math.floor((lat_max - min_y) * inv_dlat - 0.5))
        if r_start < 0:
            r_start = 0
        if r_end >= height:
            r_end = height - 1
        if r_start > r_end:
            continue

        c_start = int(math.ceil((min_x - lon_min) * inv_dlon - 0.5))
        c_end = int(math.floor((max_x - lon_min) * inv_dlon - 0.5))
        if c_start > c_end:
            continue

        denom = (y1 - y2) * (x0 - x2) + (x2 - x1) * (y0 - y2)
        if abs(denom) < 1.0e-12:
            continue
        inv_denom = 1.0 / denom

        dy12 = y1 - y2
        dx21 = x2 - x1
        dy20 = y2 - y0
        dx02 = x0 - x2

        for r in range(r_start, r_end + 1):
            py = lat_max - (r + 0.5) * dlat
            py_y2 = py - y2
            row_base = r * width

            for c_unwrapped in range(c_start, c_end + 1):
                px = lon_min + (c_unwrapped + 0.5) * dlon
                px_x2 = px - x2

                w0 = (dy12 * px_x2 + dx21 * py_y2) * inv_denom
                if w0 < eps:
                    continue
                w1 = (dy20 * px_x2 + dx02 * py_y2) * inv_denom
                if w1 < eps:
                    continue
                w2 = 1.0 - w0 - w1
                if w2 < eps:
                    continue

                h_val = w0 * z0 + w1 * z1 + w2 * z2
                biome = classify_gaia_biome(terrain_id, region_id, h_val)
                is_land = biome != "~"

                c = c_unwrapped % width
                idx = row_base + c

                # Prefer land over sea on ties/bridges, and higher elevation on land overlaps.
                prev_land = best_is_land[idx]
                if (is_land and not prev_land) or (
                    is_land == prev_land and h_val >= best_height[idx]
                ):
                    grid[idx] = biome
                    best_height[idx] = h_val
                    best_is_land[idx] = is_land

    # Clean elevation matrix: sea cells sit at 0.0 m.
    heights = [
        best_height[i] if best_is_land[i] and best_height[i] > -1.0e20 else 0.0
        for i in range(total_cells)
    ]
    rows = ["".join(grid[r * width : (r + 1) * width]) for r in range(height)]
    stats = {
        "ff7_triangles_processed": ff7_tri_used,
        "antimeridian_triangles": antimeridian_tris,
    }
    return rows, heights, stats


def stamp_midgar_landmark(rows, width, height, midgar_lon, midgar_lat):
    """Stamp circular Midgar Mako city landmark 'M' scaled proportionally to grid resolution."""
    dlon = (LON_MAX - LON_MIN) / float(width)
    dlat = (LAT_MAX - LAT_MIN) / float(height)
    center_c = int(round((midgar_lon - LON_MIN) / dlon - 0.5)) % width
    center_r = int(round((LAT_MAX - midgar_lat) / dlat - 0.5))

    grid = [list(row) for row in rows]
    radius = max(1.45, 1.45 * (float(width) / 200.0))
    radius_sq = radius * radius
    span = int(math.ceil(radius))
    stamped = 0
    for dr in range(-span, span + 1):
        rr = center_r + dr
        if rr < 0 or rr >= height:
            continue
        for dc in range(-span, span + 1):
            if dr * dr + dc * dc <= radius_sq:
                cc = (center_c + dc) % width
                if grid[rr][cc] != "~":
                    grid[rr][cc] = "M"
                    stamped += 1
    if stamped == 0 and 0 <= center_r < height:
        grid[center_r][center_c] = "M"

    return ["".join(row) for row in grid]


def apply_shallow_sea_coastline(rows, width, height):
    """Convert ocean cells ('~') adjacent (8-neighborhood) to any land cell into shallow sea ('.')."""
    out = []
    for r in range(height):
        row_chars = list(rows[r])
        for c in range(width):
            if row_chars[c] != "~":
                continue
            touches_land = False
            for dr in (-1, 0, 1):
                nr = r + dr
                if nr < 0 or nr >= height:
                    continue
                neighbor_row = rows[nr]
                for dc in (-1, 0, 1):
                    if dr == 0 and dc == 0:
                        continue
                    nc = (c + dc) % width
                    ch = neighbor_row[nc]
                    if ch != "~" and ch != ".":
                        touches_land = True
                        break
                if touches_land:
                    break
            if touches_land:
                row_chars[c] = "."
        out.append("".join(row_chars))
    return out


def compute_hillshade_rows(rows, heights, width, height):
    """Generate 4-level elevation hillshade ('0'..'3') from NW directional gradient + elevation.

    - Deep sea ('~'): uniform '1' (neutral ocean, keeps RLE compact).
    - Shallow sea ('.'): '2' (bright coastal rim highlight).
    - Land: NW directional light (azimuth 315 deg) combined with elevation component:
      '0' = shadowed slope / deep valley, '1' = flat / neutral,
      '2' = sunlit slope / hill / ridge, '3' = high mountain peak / sunlit crest.
    """
    shade_rows = []
    # Normalize slope per cell relative to resolution (480x240 has smaller step than 200x100).
    res_factor = 480.0 / float(max(1, width))
    slope_scale = 520.0 * res_factor
    inv_sqrt2 = 0.70710678

    for r in range(height):
        row_str = rows[r]
        r_n = r - 1 if r > 0 else 0
        r_s = r + 1 if r + 1 < height else height - 1
        row_base = r * width
        row_n_base = r_n * width
        row_s_base = r_s * width
        chars = []

        for c in range(width):
            biome = row_str[c]
            if biome == "~":
                chars.append("1")
                continue
            if biome == ".":
                chars.append("2")
                continue
            if biome == "M":
                chars.append("3")
                continue

            c_w = (c - 1) % width
            c_e = (c + 1) % width

            h_cur = heights[row_base + c]
            h_w = heights[row_base + c_w]
            h_e = heights[row_base + c_e]
            h_n = heights[row_n_base + c]
            h_s = heights[row_s_base + c]

            # Positive dz_dx => rises eastward => surface faces West (sunlit from NW).
            # Positive dz_dy => rises southward => surface faces North (sunlit from NW).
            dz_dx = 0.5 * (h_e - h_w)
            dz_dy = 0.5 * (h_s - h_n)
            nw_slope = inv_sqrt2 * (dz_dx + dz_dy) / slope_scale
            if nw_slope > 1.6:
                nw_slope = 1.6
            elif nw_slope < -1.6:
                nw_slope = -1.6

            elev_comp = (h_cur - 700.0) / 2200.0
            if elev_comp > 1.2:
                elev_comp = 1.2
            elif elev_comp < -0.8:
                elev_comp = -0.8

            score = 0.72 * nw_slope + 0.42 * elev_comp

            if (h_cur >= 2500.0 and nw_slope >= -0.25) or score >= 0.78:
                chars.append("3")
            elif score >= 0.20:
                chars.append("2")
            elif score <= -0.22:
                chars.append("0")
            else:
                chars.append("1")

        shade_rows.append("".join(chars))
    return shade_rows


def compute_fallback_shade_rows(rows, width, height):
    """Synthesize plausible 4-level relief when rasterized from --fallback-png without DEM."""
    biome_elev = {
        "~": 0.0,
        ".": 0.0,
        "b": 120.0,
        "r": 150.0,
        "s": 220.0,
        "g": 450.0,
        "f": 600.0,
        "j": 550.0,
        "d": 350.0,
        "w": 500.0,
        "c": 1650.0,
        "i": 1800.0,
        "m": 2700.0,
        "M": 1200.0,
    }
    heights = [0.0] * (width * height)
    for r in range(height):
        row_str = rows[r]
        base = r * width
        for c in range(width):
            heights[base + c] = biome_elev.get(row_str[c], 450.0)
    return compute_hillshade_rows(rows, heights, width, height)


def _paeth_predictor(a, b, c):
    p = a + b - c
    pa = abs(p - a)
    pb = abs(p - b)
    pc = abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    if pb <= pc:
        return b
    return c


def decode_png_rgb(png_path):
    """Minimal pure-stdlib PNG decoder returning (img_w, img_h, rgb_bytes)."""
    with open(png_path, "rb") as fh:
        data = fh.read()

    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("Not a valid PNG file: {}".format(png_path))

    pos = 8
    img_w = 0
    img_h = 0
    bit_depth = 0
    color_type = 0
    palette = None
    idat_chunks = []

    while pos + 8 <= len(data):
        chunk_len, chunk_type = struct.unpack_from(">I4s", data, pos)
        pos += 8
        chunk_data = data[pos : pos + chunk_len]
        pos += chunk_len + 4  # skip CRC

        if chunk_type == b"IHDR":
            img_w, img_h, bit_depth, color_type, comp, filt, interlace = struct.unpack(
                ">IIBBBBB", chunk_data
            )
            if bit_depth != 8 or comp != 0 or filt != 0 or interlace != 0:
                raise ValueError(
                    "Unsupported PNG format (need 8-bit non-interlaced): "
                    "depth={}, interlace={}".format(bit_depth, interlace)
                )
        elif chunk_type == b"PLTE":
            palette = chunk_data
        elif chunk_type == b"IDAT":
            idat_chunks.append(chunk_data)
        elif chunk_type == b"IEND":
            break

    if color_type == 2:
        bpp = 3
    elif color_type == 6:
        bpp = 4
    elif color_type == 3:
        bpp = 1
        if palette is None:
            raise ValueError("Indexed PNG missing PLTE chunk")
    else:
        raise ValueError("Unsupported PNG color_type: {}".format(color_type))

    raw = zlib.decompress(b"".join(idat_chunks))
    stride = img_w * bpp
    recon = bytearray(img_h * stride)
    src_pos = 0

    for y in range(img_h):
        filter_type = raw[src_pos]
        src_pos += 1
        row_start = y * stride
        prev_start = (y - 1) * stride

        for x in range(stride):
            val = raw[src_pos]
            src_pos += 1
            a = recon[row_start + x - bpp] if x >= bpp else 0
            b = recon[prev_start + x] if y > 0 else 0
            c = recon[prev_start + x - bpp] if (x >= bpp and y > 0) else 0

            if filter_type == 0:
                out_v = val
            elif filter_type == 1:
                out_v = (val + a) & 0xFF
            elif filter_type == 2:
                out_v = (val + b) & 0xFF
            elif filter_type == 3:
                out_v = (val + ((a + b) >> 1)) & 0xFF
            elif filter_type == 4:
                out_v = (val + _paeth_predictor(a, b, c)) & 0xFF
            else:
                raise ValueError("Unknown PNG filter type: {}".format(filter_type))
            recon[row_start + x] = out_v

    rgb = bytearray(img_w * img_h * 3)
    if color_type == 2:
        rgb[:] = recon
    elif color_type == 6:
        dst = 0
        for i in range(0, len(recon), 4):
            rgb[dst] = recon[i]
            rgb[dst + 1] = recon[i + 1]
            rgb[dst + 2] = recon[i + 2]
            dst += 3
    elif color_type == 3:
        dst = 0
        for idx_val in recon:
            p_off = idx_val * 3
            rgb[dst] = palette[p_off]
            rgb[dst + 1] = palette[p_off + 1]
            rgb[dst + 2] = palette[p_off + 2]
            dst += 3

    return img_w, img_h, bytes(rgb)


def classify_rgb_biome(r, g, b):
    best_code = "~"
    best_dist = 10 ** 9
    for code, (pr, pg, pb) in FALLBACK_BIOME_RGB:
        dr = r - pr
        dg = g - pg
        db = b - pb
        dist = dr * dr + dg * dg + db * db
        if dist < best_dist:
            best_dist = dist
            best_code = code
    return best_code


def rasterize_fallback_png(png_path, width, height):
    """Fallback sampler from an equirectangular/world-map PNG using pure stdlib."""
    img_w, img_h, rgb = decode_png_rgb(png_path)
    rows = []
    for r in range(height):
        src_y = min(img_h - 1, int((r + 0.5) * img_h / float(height)))
        row_chars = []
        for c in range(width):
            src_x = min(img_w - 1, int((c + 0.5) * img_w / float(width)))
            off = (src_y * img_w + src_x) * 3
            row_chars.append(classify_rgb_biome(rgb[off], rgb[off + 1], rgb[off + 2]))
        rows.append("".join(row_chars))
    return rows


def extract_poi_lookup(poi_data):
    """Build {location_id: (lon, lat)} lookup from gaia-poi.json."""
    lookup = {}
    if not poi_data:
        return lookup
    for loc in poi_data.get("locations", []):
        loc_id = loc.get("id")
        if loc_id and "longitude" in loc and "latitude" in loc:
            lookup[loc_id] = (float(loc["longitude"]), float(loc["latitude"]))
    return lookup


def get_poi_coord(poi_lookup, poi_id):
    if poi_id in poi_lookup:
        return poi_lookup[poi_id]
    if poi_id in FALLBACK_POI_COORDS:
        return FALLBACK_POI_COORDS[poi_id]
    raise KeyError("Missing POI coordinate for '{}'".format(poi_id))


def r5(val):
    return round(float(val), 5)


def r2(val):
    return round(float(val), 2)


def build_nodes_and_routes(poi_lookup):
    """Construct the exact 10 QBT World Tour nodes and progression routes (Contract 6)."""
    kalm_lon, kalm_lat = get_poi_coord(poi_lookup, "kalm")
    junon_lon, junon_lat = get_poi_coord(poi_lookup, "junon")
    condor_lon, condor_lat = get_poi_coord(poi_lookup, "fort-condor")
    costa_lon, costa_lat = get_poi_coord(poi_lookup, "costa-del-sol")
    corel_lon, corel_lat = get_poi_coord(poi_lookup, "corel-desert")
    gongaga_lon, gongaga_lat = get_poi_coord(poi_lookup, "gongaga")
    cosmo_lon, cosmo_lat = get_poi_coord(poi_lookup, "cosmo-canyon")
    nibel_lon, nibel_lat = get_poi_coord(poi_lookup, "nibelheim")
    boss_lon, boss_lat = get_poi_coord(poi_lookup, "temple-of-the-ancients")

    # Crow's Nest sits on the Junon highland cliffs between Junon and Fort Condor (~47.5, -45.7).
    crows_lon = 0.5 * (junon_lon + condor_lon)
    crows_lat = 0.5 * (junon_lat + condor_lat)

    # Shinra-8 ferry crosses the Meridian Ocean midpoint between Junon and Costa del Sol (~9.8, -24.1).
    shinra_lon = 0.5 * (junon_lon + costa_lon)
    shinra_lat = 0.5 * (junon_lat + costa_lat)

    nodes = [
        {
            "region_id": "kalm",
            "order": 1,
            "lon": r5(kalm_lon),
            "lat": r5(kalm_lat),
            "linked_mode": "tutorial",
            "label_offset": [2, -1],
        },
        {
            "region_id": "under-junon",
            "order": 2,
            "lon": r5(junon_lon),
            "lat": r5(junon_lat),
            "linked_mode": None,
            "label_offset": [2, -1],
        },
        {
            "region_id": "crows-nest",
            "order": 3,
            "lon": r5(crows_lon),
            "lat": r5(crows_lat),
            "linked_mode": None,
            "label_offset": [2, 1],
        },
        {
            "region_id": "shinra-8",
            "order": 4,
            "lon": r5(shinra_lon),
            "lat": r5(shinra_lat),
            "linked_mode": "tournament",
            "label_offset": [2, -1],
        },
        {
            "region_id": "costa-del-sol",
            "order": 5,
            "lon": r5(costa_lon),
            "lat": r5(costa_lat),
            "linked_mode": "carnival",
            "label_offset": [2, -1],
        },
        {
            "region_id": "corel",
            "order": 6,
            "lon": r5(corel_lon),
            "lat": r5(corel_lat),
            "linked_mode": "gold_saucer",
            "label_offset": [2, 0],
        },
        {
            "region_id": "gongaga",
            "order": 7,
            "lon": r5(gongaga_lon),
            "lat": r5(gongaga_lat),
            "linked_mode": None,
            "label_offset": [2, 1],
        },
        {
            "region_id": "cosmo-canyon",
            "order": 8,
            "lon": r5(cosmo_lon),
            "lat": r5(cosmo_lat),
            "linked_mode": None,
            "label_offset": [-13, 0],
        },
        {
            "region_id": "nibel",
            "order": 9,
            "lon": r5(nibel_lon),
            "lat": r5(nibel_lat),
            "linked_mode": None,
            "label_offset": [-9, -1],
        },
        {
            "region_id": "boss",
            "order": 10,
            "lon": r5(boss_lon),
            "lat": r5(boss_lat),
            "linked_mode": None,
            "label_offset": [2, 1],
        },
    ]

    mine_lon, mine_lat = poi_lookup.get("mythril-mine", (80.71, -43.01))
    ncorel_lon, ncorel_lat = poi_lookup.get("north-corel", (-46.89, -13.22))

    routes = [
        {
            "id": "kalm-to-junon",
            "from": "kalm",
            "to": "under-junon",
            "kind": "land",
            "waypoints": [
                [r2(kalm_lon), r2(kalm_lat)],
                [r2(0.5 * (kalm_lon + mine_lon)), r2(0.5 * (kalm_lat + mine_lat))],
                [r2(mine_lon), r2(mine_lat)],
                [r2(junon_lon), r2(junon_lat)],
            ],
        },
        {
            "id": "junon-to-crows-nest",
            "from": "under-junon",
            "to": "crows-nest",
            "kind": "land",
            "waypoints": [
                [r2(junon_lon), r2(junon_lat)],
                [r2(0.5 * (junon_lon + crows_lon)), r2(0.5 * (junon_lat + crows_lat))],
                [r2(crows_lon), r2(crows_lat)],
            ],
        },
        {
            "id": "junon-to-shinra-8",
            "from": "under-junon",
            "to": "shinra-8",
            "kind": "sea",
            "waypoints": [
                [r2(junon_lon), r2(junon_lat)],
                [r2(0.5 * (junon_lon + shinra_lon)), r2(0.5 * (junon_lat + shinra_lat))],
                [r2(shinra_lon), r2(shinra_lat)],
            ],
        },
        {
            "id": "shinra-8-to-costa",
            "from": "shinra-8",
            "to": "costa-del-sol",
            "kind": "sea",
            "waypoints": [
                [r2(shinra_lon), r2(shinra_lat)],
                [r2(0.5 * (shinra_lon + costa_lon)), r2(0.5 * (shinra_lat + costa_lat))],
                [r2(costa_lon), r2(costa_lat)],
            ],
        },
        {
            "id": "costa-to-corel",
            "from": "costa-del-sol",
            "to": "corel",
            "kind": "land",
            "waypoints": [
                [r2(costa_lon), r2(costa_lat)],
                [r2(ncorel_lon), r2(ncorel_lat)],
                [r2(corel_lon), r2(corel_lat)],
            ],
        },
        {
            "id": "corel-to-gongaga",
            "from": "corel",
            "to": "gongaga",
            "kind": "land",
            "waypoints": [
                [r2(corel_lon), r2(corel_lat)],
                [r2(0.5 * (corel_lon + gongaga_lon)), r2(0.5 * (corel_lat + gongaga_lat))],
                [r2(gongaga_lon), r2(gongaga_lat)],
            ],
        },
        {
            "id": "gongaga-to-cosmo",
            "from": "gongaga",
            "to": "cosmo-canyon",
            "kind": "land",
            "waypoints": [
                [r2(gongaga_lon), r2(gongaga_lat)],
                [r2(0.5 * (gongaga_lon + cosmo_lon)), r2(0.5 * (gongaga_lat + cosmo_lat))],
                [r2(cosmo_lon), r2(cosmo_lat)],
            ],
        },
        {
            "id": "cosmo-to-nibel",
            "from": "cosmo-canyon",
            "to": "nibel",
            "kind": "land",
            "waypoints": [
                [r2(cosmo_lon), r2(cosmo_lat)],
                [r2(0.5 * (cosmo_lon + nibel_lon) - 4.0), r2(0.5 * (cosmo_lat + nibel_lat))],
                [r2(nibel_lon), r2(nibel_lat)],
            ],
        },
        {
            "id": "gongaga-to-boss",
            "from": "gongaga",
            "to": "boss",
            "kind": "boss",
            "waypoints": [
                [r2(gongaga_lon), r2(gongaga_lat)],
                [r2(0.5 * (gongaga_lon + boss_lon)), r2(0.5 * (gongaga_lat + boss_lat) - 4.0)],
                [r2(boss_lon), r2(boss_lat)],
            ],
        },
    ]

    return nodes, routes


def validate_catalog(catalog, expected_rows, expected_shade_rows):
    """Self-validate generated Contract 6 v2 JSON and exact RLE round-trip."""
    width = catalog["width"]
    height = catalog["height"]
    biomes = catalog["biomes"]
    rows_rle = catalog["rows_rle"]
    shade_rows_rle = catalog["shade_rows_rle"]

    if catalog["schema_version"] != SCHEMA_VERSION:
        raise ValueError("Expected schema_version {}".format(SCHEMA_VERSION))
    if len(rows_rle) != height:
        raise ValueError("rows_rle count mismatch: {} != {}".format(len(rows_rle), height))
    if len(shade_rows_rle) != height:
        raise ValueError(
            "shade_rows_rle count mismatch: {} != {}".format(len(shade_rows_rle), height)
        )

    valid_biomes = set(biomes.keys())
    valid_shades = set(SHADE_LABELS.keys())

    for idx in range(height):
        dec_row = decode_biome_rle(rows_rle[idx])
        if len(dec_row) != width or dec_row != expected_rows[idx]:
            raise ValueError("Biome RLE round-trip failed at row {}".format(idx))
        bad = set(dec_row) - valid_biomes
        if bad:
            raise ValueError("Row {} contains unknown biome char(s): {}".format(idx, sorted(bad)))

        dec_shade = decode_shade_rle(shade_rows_rle[idx])
        if len(dec_shade) != width or dec_shade != expected_shade_rows[idx]:
            raise ValueError("Shade RLE round-trip failed at row {}".format(idx))
        bad_s = set(dec_shade) - valid_shades
        if bad_s:
            raise ValueError("Row {} contains unknown shade char(s): {}".format(idx, sorted(bad_s)))

    expected_region_ids = [
        "kalm",
        "under-junon",
        "crows-nest",
        "shinra-8",
        "costa-del-sol",
        "corel",
        "gongaga",
        "cosmo-canyon",
        "nibel",
        "boss",
    ]
    nodes = catalog["nodes"]
    if [n["region_id"] for n in nodes] != expected_region_ids:
        raise ValueError("Node region_id list does not match Contract 6 order")

    allowed_modes = (None, "tutorial", "tournament", "carnival", "gold_saucer")
    for node in nodes:
        if node["linked_mode"] not in allowed_modes:
            raise ValueError("Invalid linked_mode: {!r}".format(node["linked_mode"]))
        if not (LON_MIN <= node["lon"] <= LON_MAX and LAT_MIN <= node["lat"] <= LAT_MAX):
            raise ValueError("Node '{}' out of lon/lat bounds".format(node["region_id"]))

    node_ids = set(expected_region_ids)
    allowed_kinds = ("land", "sea", "boss")
    for route in catalog["routes"]:
        if route["kind"] not in allowed_kinds:
            raise ValueError("Invalid route kind: {!r}".format(route["kind"]))
        if route["from"] not in node_ids or route["to"] not in node_ids:
            raise ValueError("Route '{}' references unknown node".format(route["id"]))
        if len(route["waypoints"]) < 2:
            raise ValueError("Route '{}' must have at least 2 waypoints".format(route["id"]))


def render_ascii_preview(rows, nodes, width, height, preview_w=100, preview_h=40):
    """Render a compact ASCII preview of the biome grid with the 10 numbered QBT nodes."""
    canvas = []
    for pr in range(preview_h):
        sr = min(height - 1, int((pr + 0.5) * height / float(preview_h)))
        line = []
        for pc in range(preview_w):
            sc = min(width - 1, int((pc + 0.5) * width / float(preview_w)))
            ch = rows[sr][sc]
            line.append(" " if ch == "~" else ch)
        canvas.append(line)

    for node in nodes:
        lon = node["lon"]
        lat = node["lat"]
        pc = int((lon - LON_MIN) / (LON_MAX - LON_MIN) * preview_w)
        pr = int((LAT_MAX - lat) / (LAT_MAX - LAT_MIN) * preview_h)
        pc = max(0, min(preview_w - 1, pc))
        pr = max(0, min(preview_h - 1, pr))
        marker = "B" if node["order"] == 10 else str(node["order"])
        canvas[pr][pc] = marker

    border = "+" + ("-" * preview_w) + "+"
    lines = [border]
    for row_chars in canvas:
        lines.append("|" + "".join(row_chars) + "|")
    lines.append(border)
    lines.append(
        "Nodes: 1=kalm 2=under-junon 3=crows-nest 4=shinra-8 5=costa-del-sol "
        "6=corel 7=gongaga 8=cosmo-canyon 9=nibel B=boss  (M=Midgar, .=shallow_sea)"
    )
    return "\n".join(lines)


def compute_char_counts(rows, keys):
    counts = {code: 0 for code in keys}
    for row in rows:
        for ch in row:
            counts[ch] = counts.get(ch, 0) + 1
    return counts


def parse_args(argv):
    default_out = os.path.join(
        os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
        "assets",
        "data",
        "gaia_map.v1.json",
    )
    parser = argparse.ArgumentParser(
        description=(
            "Build QBT Contract 6 v2 pure-text Gaia world map JSON (480x240 RLE + hillshade) "
            "from local GaiaGIS workspace or fallback PNG."
        )
    )
    parser.add_argument(
        "--gaia-workspace",
        default=None,
        help="Read-only directory containing gaia-meta.json, gaia-mesh.bin, and gaia-poi.json.",
    )
    parser.add_argument(
        "--fallback-png",
        default=None,
        help="Optional read-only world-map PNG used if --gaia-workspace is not provided.",
    )
    parser.add_argument(
        "--output",
        default=default_out,
        help="Output JSON path (default: assets/data/gaia_map.v1.json).",
    )
    parser.add_argument("--width", type=int, default=DEFAULT_WIDTH, help="Grid width (default: 480).")
    parser.add_argument("--height", type=int, default=DEFAULT_HEIGHT, help="Grid height (default: 240).")
    parser.add_argument(
        "--preview",
        action="store_true",
        help="Print a compact ASCII preview of continents, coastlines, and 10 QBT nodes.",
    )
    return parser.parse_args(argv)


def main(argv=None):
    configure_stdio()
    args = parse_args(sys.argv[1:] if argv is None else argv)

    if not args.gaia_workspace and not args.fallback_png:
        sys.stderr.write("Error: specify either --gaia-workspace <DIR> or --fallback-png <PATH>.\n")
        return 2

    width = args.width
    height = args.height
    mercator_max_lat = DEFAULT_MERCATOR_MAX_LAT
    poi_lookup = {}
    stats = {}
    heights = None

    if args.gaia_workspace:
        meta, poi_data, mesh_bytes = read_gaia_workspace(args.gaia_workspace)
        mercator_max_lat = float(meta.get("phi_max_deg", DEFAULT_MERCATOR_MAX_LAT))
        poi_lookup = extract_poi_lookup(poi_data)
        verts, indices, attrs, _v_count, t_count = parse_gaia_mesh(meta, mesh_bytes)
        rows, heights, stats = rasterize_gaia_mesh(verts, indices, attrs, t_count, width, height)
    else:
        rows = rasterize_fallback_png(args.fallback_png, width, height)

    midgar_lon, midgar_lat = get_poi_coord(poi_lookup, "midgar")
    rows = stamp_midgar_landmark(rows, width, height, midgar_lon, midgar_lat)
    rows = apply_shallow_sea_coastline(rows, width, height)

    if heights is not None:
        shade_rows = compute_hillshade_rows(rows, heights, width, height)
    else:
        shade_rows = compute_fallback_shade_rows(rows, width, height)

    rows_rle = [encode_biome_rle(row) for row in rows]
    shade_rows_rle = [encode_shade_rle(row) for row in shade_rows]
    nodes, routes = build_nodes_and_routes(poi_lookup)

    catalog = {
        "schema_version": SCHEMA_VERSION,
        "projection_source": PROJECTION_SOURCE,
        "width": width,
        "height": height,
        "lon_min": LON_MIN,
        "lon_max": LON_MAX,
        "lat_min": LAT_MIN,
        "lat_max": LAT_MAX,
        "mercator_max_lat": mercator_max_lat,
        "biomes": BIOME_LEGEND,
        "rows_rle": rows_rle,
        "shade_rows_rle": shade_rows_rle,
        "nodes": nodes,
        "routes": routes,
    }

    validate_catalog(catalog, rows, shade_rows)

    out_dir = os.path.dirname(os.path.abspath(args.output))
    if out_dir and not os.path.isdir(out_dir):
        os.makedirs(out_dir)
    with open(args.output, "w", encoding="utf-8", newline="\n") as fh:
        json.dump(catalog, fh, ensure_ascii=False, indent=2)
        fh.write("\n")

    total_cells = width * height
    biome_counts = compute_char_counts(rows, BIOME_LEGEND.keys())
    shade_counts = compute_char_counts(shade_rows, SHADE_LABELS.keys())
    land_shade_counts = {k: 0 for k in SHADE_LABELS}
    land_total = 0
    for r in range(height):
        br = rows[r]
        sr = shade_rows[r]
        for c in range(width):
            if br[c] != "~" and br[c] != ".":
                land_shade_counts[sr[c]] += 1
                land_total += 1

    file_size = os.path.getsize(args.output)
    print(
        "Wrote {} ({} bytes / {:.2f} KB, {}x{} grid, schema v{}, {} nodes, {} routes)".format(
            args.output,
            file_size,
            file_size / 1024.0,
            width,
            height,
            SCHEMA_VERSION,
            len(nodes),
            len(routes),
        )
    )
    if stats:
        print(
            "Processed {} FF7 triangles ({} antimeridian crossings)".format(
                stats["ff7_triangles_processed"], stats["antimeridian_triangles"]
            )
        )
    print("Biome distribution (total {} cells):".format(total_cells))
    for code, name in BIOME_LEGEND.items():
        cnt = biome_counts.get(code, 0)
        pct = 100.0 * cnt / float(total_cells)
        print("  '{}' {:12s}: {:6d} ({:5.2f}%)".format(code, name, cnt, pct))

    print("Hillshade distribution (all {} cells / land {} cells):".format(total_cells, land_total))
    for code in ("0", "1", "2", "3"):
        all_cnt = shade_counts.get(code, 0)
        all_pct = 100.0 * all_cnt / float(total_cells)
        land_cnt = land_shade_counts.get(code, 0)
        land_pct = 100.0 * land_cnt / float(max(1, land_total))
        print(
            "  '{}' {:14s}: {:6d} ({:5.2f}% all) | {:6d} ({:5.2f}% land)".format(
                code, SHADE_LABELS[code], all_cnt, all_pct, land_cnt, land_pct
            )
        )

    if args.preview:
        print("")
        print(render_ascii_preview(rows, nodes, width, height))

    return 0


if __name__ == "__main__":
    sys.exit(main())

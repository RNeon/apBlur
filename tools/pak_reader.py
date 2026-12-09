"""Minimal reader for Blur (2010) 2KAP (.pak) and OLTX (.loc) files."""
from __future__ import annotations

import struct
import zlib
from dataclasses import dataclass
from pathlib import Path

PAK_XOR_KEY = b"xVXo40j3@$%\\%`"


@dataclass
class PakFileEntry:
    path: str
    uncompressed_size: int
    compressed_size: int
    start_page: int
    flags: int


class BlurPakReader:
    def __init__(self, pak_path: Path) -> None:
        self.pak_path = pak_path
        self._fp = pak_path.open("rb")
        header = self._fp.read(0x30)
        if header[:4] != b"2KAP":
            raise ValueError(f"{pak_path} is not a valid 2KAP archive")
        self.version, self.page_size, _ = struct.unpack_from("<3I", header, 4)

        self._fp.seek(self.page_size)
        name_len = struct.unpack("<I", self._fp.read(4))[0]
        raw_names = bytearray(self._fp.read(name_len))
        for i in range(name_len):
            raw_names[i] ^= PAK_XOR_KEY[(i + 1) % len(PAK_XOR_KEY)]
        names_blob = bytes(raw_names)

        aligned_name_table = (
            (4 + name_len + self.page_size - 1) // self.page_size * self.page_size
        )
        self._fp.seek(self.page_size + aligned_name_table)
        count, table_bytes = struct.unpack("<II", self._fp.read(8))
        stride = table_bytes // count if count else 40
        raw_table = self._fp.read(count * stride)

        self.files: list[PakFileEntry] = []
        for idx in range(count):
            fields = struct.unpack_from("<10I", raw_table, idx * stride)
            name_ofs = fields[1]
            nul_pos = names_blob.index(b"\0", name_ofs)
            entry_path = names_blob[name_ofs:nul_pos].decode("latin1")
            usize, csize, page, flags = fields[3], fields[9], fields[6], fields[7]
            if usize or csize:
                self.files.append(PakFileEntry(entry_path, usize, csize, page, flags))

    def close(self) -> None:
        self._fp.close()

    def __enter__(self) -> "BlurPakReader":
        return self

    def __exit__(self, *_: object) -> None:
        self.close()

    def read_entry(self, entry: PakFileEntry) -> bytes:
        self._fp.seek(entry.start_page * self.page_size)
        raw = self._fp.read(entry.compressed_size)
        if entry.compressed_size == entry.uncompressed_size:
            return raw
        if raw[:1] == b"\x78" and raw[1:2] in (b"\x01", b"\x5e", b"\x9c", b"\xda"):
            return zlib.decompress(raw)
        pos = 4
        out = bytearray()
        while len(out) < entry.uncompressed_size:
            chunk_len = struct.unpack_from("<I", raw, pos)[0]
            out += zlib.decompressobj(-15).decompress(raw[pos + 4 : pos + 4 + chunk_len])
            pos += 4 + chunk_len
        return bytes(out)

    def read_by_path(self, internal_path: str) -> bytes:
        normalized = internal_path.replace("/", "\\").lower()
        if not normalized.startswith("\\"):
            normalized = "\\" + normalized
        for entry in self.files:
            if entry.path.lower() == normalized:
                return self.read_entry(entry)
        raise KeyError(f"Path not found in {self.pak_path.name}: {internal_path}")


def parse_oltx_loc(data: bytes) -> dict[str, dict[str, str]]:
    """Parse an OLTX (.loc) localization blob into {lang_code: {key_name: text}}."""
    if data[:4] != b"OLTX":
        raise ValueError("Invalid OLTX header")
    num_langs = struct.unpack_from("<I", data, 0x14)[0]
    langs: list[tuple[str, int]] = []
    for i in range(num_langs):
        off = 0x1C + 24 * i
        lang_code = data[off : off + 4].rstrip(b"\0").decode("ascii")
        block_ofs = struct.unpack_from("<I", data, off + 16)[0]
        langs.append((lang_code, block_ofs))

    key_block = 0x1C + 24 * num_langs
    key_count = struct.unpack_from("<I", data, key_block)[0]
    keys: dict[int, str] = {}
    for i in range(key_count):
        key_hash, str_ofs = struct.unpack_from("<II", data, key_block + 8 + 8 * i)
        start = key_block + str_ofs
        end = data.index(b"\0", start)
        keys[key_hash] = data[start:end].decode("latin1")

    result: dict[str, dict[str, str]] = {}
    for lang_code, base in langs:
        str_count = struct.unpack_from("<I", data, base)[0]
        lang_map: dict[str, str] = {}
        for i in range(str_count):
            str_hash, str_ofs = struct.unpack_from("<II", data, base + 8 + 8 * i)
            start = base + str_ofs
            end = start
            while data[end : end + 2] != b"\0\0":
                end += 2
            key_name = keys.get(str_hash, f"0x{str_hash:08X}")
            lang_map[key_name] = data[start:end].decode("utf-16-le", errors="replace")
        result[lang_code] = lang_map
    return result

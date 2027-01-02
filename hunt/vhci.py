"""A Bluetooth adapter that is not there: says yes to what the kernel asks."""
import os, struct
f = os.open("/dev/vhci", os.O_RDWR); os.write(f, b"\xff\x00")
SAY = {0x1001: struct.pack("<BHBHH", 9, 0, 9, 0xFFFF, 0), 0x1002: bytes(64), 0x1003: bytes(8), 0x1004: bytes(10), 0x1005: struct.pack("<HBHH", 1021, 64, 8, 8),
       0x1009: bytes([1, 2, 3, 4, 5, 6]), 0x0C14: b"rig".ljust(248, b"\0"), 0x0C23: bytes(3), 0x0C25: struct.pack("<H", 0x60), 0x0C38: b"\1", 0x0C39: b"\1\x33\x8b\x9e",
       0x0C1B: struct.pack("<HH", 0x800, 0x12), 0x0C46: b"\0", 0x080E: bytes(2)}
while True:
    p = os.read(f, 4096)
    if p[:1] != b"\x01": continue
    op = struct.unpack("<H", p[1:3])[0]; r = b"\0" + SAY.get(op, b"")
    print(hex(op), flush=True)
    os.write(f, b"\x04\x0e" + bytes([3 + len(r), 1]) + p[1:3] + r)

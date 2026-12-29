# Convert the vector mark to the StatusNotifierItem wire format at build time.
import gi
gi.require_version('GdkPixbuf', '2.0')
from gi.repository import GdkPixbuf
from pathlib import Path
with Path("build/pixels.h").open("w") as out:
    sizes = [16, 22, 24, 32, 48, 64]
    for size in sizes:
        image = GdkPixbuf.Pixbuf.new_from_file_at_scale("codepick.svg", size, size, True)
        rgba = image.get_pixels()
        assert len(rgba) == size * size * 4
        argb = bytearray(len(rgba))
        for i in range(4):
            argb[i::4] = rgba[(i - 1) % 4::4]
        print(f"static const unsigned char pix{size}[] = {{", file=out)
        for i in range(0, len(argb), 32):
            print(",".join(map(str, argb[i:i+32])) + ",", file=out)
        print("};", file=out)
    print("static const struct { int size; const unsigned char *bytes; } icons[] = {", file=out)
    for size in sizes:
        print(f"{{{size}, pix{size}}},", file=out)
    print("};", file=out)


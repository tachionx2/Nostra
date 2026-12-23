import sys
from PIL import Image, ImageDraw
s = 1024; k = s / 108; i = Image.new("RGBA", (s, s), (0, 0, 0, 0)); d = ImageDraw.Draw(i)
d.rounded_rectangle((0, 0, s - 1, s - 1), 24 * k, fill="#0d5c55"); w = int(9 * k); c = "#f3efe4"
d.arc((30.5 * k, 24.5 * k, 77.5 * k, 63.5 * k), 180, 360, fill=c, width=w)
for x in (35, 73): d.line((x * k, 44 * k, x * k, 75 * k), fill=c, width=w); d.ellipse(((x - 4.5) * k, 70.5 * k, (x + 4.5) * k, 79.5 * k), fill=c)
d.ellipse((47 * k, 49 * k, 61 * k, 63 * k), fill="#f0a63c")
i.save(sys.argv[1], sizes=[(16, 16), (32, 32), (48, 48), (256, 256)])

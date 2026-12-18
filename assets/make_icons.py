from PIL import Image, ImageDraw, ImageFont
import os

HERE = os.path.dirname(os.path.abspath(__file__))


def load_font(size):
    for name in ("msyhbd.ttc", "msyh.ttc", "simhei.ttf", "arialbd.ttf", "arial.ttf"):
        path = os.path.join(r"C:\Windows\Fonts", name)
        if os.path.exists(path):
            try:
                return ImageFont.truetype(path, size)
            except Exception:
                pass
    return ImageFont.load_default()


def make(text, bg, name, font_size):
    size = 64
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([2, 2, size - 3, size - 3], radius=14, fill=bg)
    font = load_font(font_size)
    box = d.textbbox((0, 0), text, font=font)
    w, h = box[2] - box[0], box[3] - box[1]
    x = (size - w) / 2 - box[0]
    y = (size - h) / 2 - box[1]
    d.text((x, y), text, font=font, fill=(255, 255, 255, 255))
    out = os.path.join(HERE, name)
    img.save(out, sizes=[(16, 16), (32, 32), (48, 48)])
    print(out)


os.makedirs(HERE, exist_ok=True)
make("中", (47, 111, 235, 255), "cn.ico", 42)
make("EN", (68, 68, 68, 255), "en.ico", 34)

"""Cuts the fonts of the page down to the letters that it needs: make.py <folder with the fonts>

NotoSans(Thai)-(Regular|Bold).ttf are from the package fonts-noto-core of Debian 13. It needs fonttools and brotli."""
import pathlib
import sys

from fontTools import subset

here = pathlib.Path(__file__).parent
latin = "".join(map(chr, range(0x20, 0x7F))) + "“”‘’–…⌫×"
thai = "".join(map(chr, range(0xE01, 0xE5C))) + "\u25cc "
for name, source, letters in [
    ("latin-regular", "NotoSans-Regular", latin),
    ("latin-bold", "NotoSans-Bold", latin),
    ("thai-regular", "NotoSansThai-Regular", thai),
    ("thai-bold", "NotoSansThai-Bold", thai),
]:
    options = subset.Options(flavor="woff2", layout_features=["*"])
    font = subset.load_font(str(pathlib.Path(sys.argv[1]) / f"{source}.ttf"), options)
    cutter = subset.Subsetter(options)
    cutter.populate(text=letters)
    cutter.subset(font)
    subset.save_font(font, str(here / f"{name}.woff2"), options)

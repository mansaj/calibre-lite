#!/usr/bin/env python3
# Generate the tiny test fixture files under tests/fixtures/ (committed).
from pathlib import Path
import zipfile

ROOT = Path(__file__).resolve().parent.parent
FIX = ROOT / "tests" / "fixtures"
FIX.mkdir(parents=True, exist_ok=True)

# A 1x1 transparent PNG.
PNG_1X1 = bytes.fromhex("89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000d49444154789c6360000000020001e221bc330000000049454e44ae426082")


def make_epub(path, title, author, cover=True):
    container = (
        '<?xml version="1.0"?>\n'
        '<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">\n'
        '  <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>\n'
        '</container>\n'
    )
    manifest_cover = (
        '<item id="cover-img" href="cover.png" media-type="image/png" properties="cover-image"/>'
        if cover else ""
    )
    opf = (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<package xmlns="http://www.idpf.org/2007/opf" version="3.0">\n'
        '  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">\n'
        '    <dc:title>' + title + '</dc:title>\n'
        '    <dc:creator>' + author + '</dc:creator>\n'
        '  </metadata>\n'
        '  <manifest>\n'
        '    <item id="text" href="text.xhtml" media-type="application/xhtml+xml"/>\n'
        '    ' + manifest_cover + '\n'
        '  </manifest>\n'
        '  <spine><itemref idref="text"/></spine>\n'
        '</package>\n'
    )
    with zipfile.ZipFile(path, "w") as z:
        z.writestr(zipfile.ZipInfo("mimetype"), "application/epub+zip")
        z.writestr("META-INF/container.xml", container)
        z.writestr("OEBPS/content.opf", opf)
        z.writestr("OEBPS/text.xhtml", "<html><body><p>Hello.</p></body></html>")
        if cover:
            z.writestr("OEBPS/cover.png", PNG_1X1)


def make_docx(path, title, author):
    core = (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" '
        'xmlns:dc="http://purl.org/dc/elements/1.1/">\n'
        '  <dc:title>' + title + '</dc:title><dc:creator>' + author + '</dc:creator>\n'
        '</cp:coreProperties>'
    )
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("[Content_Types].xml", "<Types/>")
        z.writestr("docProps/core.xml", core)


def make_pdf(path, title="The Sample PDF", author="PDF Author"):
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R >>",
        b"<< /Length 0 >>\nstream\n\nendstream",
        b"<< /Title (" + title.encode() + b") /Author (" + author.encode() + b") >>",
    ]
    out = bytearray(b"%PDF-1.4\n")
    offsets = []
    for i, body in enumerate(objects, start=1):
        offsets.append(len(out))
        out += f"{i} 0 obj\n".encode() + body + b"\nendobj\n"
    xref_at = len(out)
    out += f"xref\n0 {len(objects) + 1}\n".encode()
    out += b"0000000000 65535 f \n"
    for off in offsets:
        out += f"{off:010d} 00000 n \n".encode()
    out += f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref_at}\n%%EOF\n".encode()
    path.write_bytes(bytes(out))


make_epub(FIX / "sample.epub", "The Sample Book", "Ada Author")
make_epub(FIX / "plain.epub", "Plain Book", "Ada Author", cover=False)
make_docx(FIX / "sample.docx", "The Sample Doc", "Doc Author")
make_pdf(FIX / "sample.pdf")
make_pdf(FIX / "same.pdf", "The Sample Book", "Ada Author")
make_pdf(FIX / "other.pdf", "The Sample Book", "Someone Else")
(FIX / "sample.txt").write_text("Just some text.\n")
(FIX / "corrupt.epub").write_bytes(b"this is not a zip archive at all")

# A valid zip that is not a readable EPUB package (stands in for a DRM-encrypted file).
with zipfile.ZipFile(FIX / "encrypted.epub", "w") as z:
    z.writestr(zipfile.ZipInfo("mimetype"), "application/epub+zip")

print("fixtures written to", FIX)

import os
import hashlib

# Monkeypatch hashlib.md5 to resolve reportlab compatibility issue on this environment
orig_md5 = hashlib.md5
def patched_md5(*args, **kwargs):
    kwargs.pop("usedforsecurity", None)
    return orig_md5(*args, **kwargs)
hashlib.md5 = patched_md5

from reportlab.pdfgen import canvas
from reportlab.lib.colors import red, green, blue, yellow, black, white
from PIL import Image
import pikepdf

def generate():
    os.makedirs("test-fixtures", exist_ok=True)

    # Helper to generate a standard canvas page
    def draw_standard_content(c, title):
        c.setFont("Helvetica-Bold", 24)
        c.drawString(100, 700, title)
        c.setFont("Helvetica", 12)
        c.drawString(100, 650, "This is a programmatically generated test page.")
        c.drawString(100, 630, "It contains some basic text elements to satisfy parsing.")

    # 1. Standard PDF
    c = canvas.Canvas("test-fixtures/standard.pdf", pagesize=(612, 792))
    draw_standard_content(c, "Standard Test Document")
    c.showPage()
    c.save()

    # 2. Chinese filename PDF
    c = canvas.Canvas("test-fixtures/中文名称资料.pdf", pagesize=(612, 792))
    draw_standard_content(c, "Chinese Path Test Document")
    c.showPage()
    c.save()

    # 3. Path with spaces PDF
    c = canvas.Canvas("test-fixtures/path with spaces.pdf", pagesize=(612, 792))
    draw_standard_content(c, "Path Spaces Test Document")
    c.showPage()
    c.save()

    # 4. Chinese directory
    os.makedirs("test-fixtures/中文目录", exist_ok=True)
    c = canvas.Canvas("test-fixtures/中文目录/doc.pdf", pagesize=(612, 792))
    draw_standard_content(c, "Nested Chinese Folder Document")
    c.showPage()
    c.save()

    # 5. Rotated 90 PDF
    c = canvas.Canvas("test-fixtures/rotated_90.pdf", pagesize=(612, 792))
    c.setPageRotation(90)
    draw_standard_content(c, "Rotated 90 Deg Document")
    c.showPage()
    c.save()

    # 6. Non-zero MediaBox/CropBox PDF
    c = canvas.Canvas("test-fixtures/non_zero_origin.pdf", pagesize=(612, 792))
    c.setCropBox((100, 100, 712, 892))
    c.setFont("Helvetica-Bold", 24)
    c.drawString(150, 700, "Non-Zero Origin Document")
    c.setFont("Helvetica", 12)
    c.drawString(150, 650, "Visible origin has been shifted to (100, 100).")
    c.showPage()
    c.save()

    # 7. Four colors crop verification PDF (2x2 Grid)
    # Total size 600 x 800
    c = canvas.Canvas("test-fixtures/crop_test.pdf", pagesize=(600, 800))
    # Top-Left: Red
    c.setFillColor(red)
    c.rect(0, 400, 300, 400, fill=True, stroke=False)
    c.setFillColor(white)
    c.setFont("Helvetica-Bold", 20)
    c.drawString(80, 600, "RED_REGION")

    # Top-Right: Green
    c.setFillColor(green)
    c.rect(300, 400, 300, 400, fill=True, stroke=False)
    c.setFillColor(white)
    c.drawString(380, 600, "GREEN_REGION")

    # Bottom-Left: Blue
    c.setFillColor(blue)
    c.rect(0, 0, 300, 400, fill=True, stroke=False)
    c.setFillColor(white)
    c.drawString(80, 200, "BLUE_REGION")

    # Bottom-Right: Yellow
    c.setFillColor(yellow)
    c.rect(300, 0, 300, 400, fill=True, stroke=False)
    c.setFillColor(black)
    c.drawString(380, 200, "YELLOW_REGION")

    c.showPage()
    c.save()

    # 8. Scanned PDF (renders image using Pillow)
    img_path = "test-fixtures/temp_pillow_scan.png"
    img = Image.new("RGB", (400, 400), color="blue")
    img.save(img_path)

    c = canvas.Canvas("test-fixtures/scanned_image.pdf", pagesize=(612, 792))
    c.drawString(100, 750, "Scanned Image Document Mock")
    c.drawImage(img_path, 106, 196, width=400, height=400)
    c.showPage()
    c.save()
    if os.path.exists(img_path):
        os.remove(img_path)

    # 9. Ultra-large page PDF (10000x10000 points)
    c = canvas.Canvas("test-fixtures/large_page_size.pdf", pagesize=(10000, 10000))
    c.setFont("Helvetica-Bold", 200)
    c.drawString(1000, 8000, "Ultra Large Page Document (10000x10000)")
    c.showPage()
    c.save()

    # 10. Invalid PDF
    with open("test-fixtures/invalid.pdf", "wb") as f:
        f.write(b"NOT_A_PDF_FILE_HEADER_TRUNCATED_AND_BAD_FORMAT")

    # 11. Password protected PDF (using pikepdf)
    with pikepdf.open("test-fixtures/standard.pdf") as pdf:
        pdf.save(
            "test-fixtures/password_protected.pdf",
            encryption=pikepdf.Encryption(owner="password", user="password")
        )

    print("Test fixtures generated successfully inside 'test-fixtures/' directory.")

if __name__ == "__main__":
    generate()

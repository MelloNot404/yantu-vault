import os

MINIMAL_PDF_BYTES = b"""%PDF-1.4
1 0 obj <</Type /Catalog /Pages 2 0 R>> endobj
2 0 obj <</Type /Pages /Kids [3 0 R] /Count 1>> endobj
3 0 obj <</Type /Page /Parent 2 0 R /Resources <<>> /MediaBox [0 0 612 792] /Contents 4 0 R>> endobj
4 0 obj <</Length 21>> stream
BT /F1 12 Tf ET
endstream
endobj
xref
0 5
0000000000 65535 f
0000000009 00000 n
0000000056 00000 n
0000000111 00000 n
0000000212 00000 n
trailer <</Size 5 /Root 1 0 R>>
startxref
282
%%EOF
"""

# Rotated page PDF
ROTATED_PDF_BYTES = b"""%PDF-1.4
1 0 obj <</Type /Catalog /Pages 2 0 R>> endobj
2 0 obj <</Type /Pages /Kids [3 0 R] /Count 1>> endobj
3 0 obj <</Type /Page /Parent 2 0 R /Resources <<>> /MediaBox [0 0 612 792] /Rotate 90 /Contents 4 0 R>> endobj
4 0 obj <</Length 21>> stream
BT /F1 12 Tf ET
endstream
endobj
xref
0 5
0000000000 65535 f
0000000009 00000 n
0000000056 00000 n
0000000111 00000 n
0000000222 00000 n
trailer <</Size 5 /Root 1 0 R>>
startxref
292
%%EOF
"""

# Non-zero origin PDF MediaBox
NONZERO_PDF_BYTES = b"""%PDF-1.4
1 0 obj <</Type /Catalog /Pages 2 0 R>> endobj
2 0 obj <</Type /Pages /Kids [3 0 R] /Count 1>> endobj
3 0 obj <</Type /Page /Parent 2 0 R /Resources <<>> /MediaBox [100 100 712 892] /Contents 4 0 R>> endobj
4 0 obj <</Length 21>> stream
BT /F1 12 Tf ET
endstream
endobj
xref
0 5
0000000000 65535 f
0000000009 00000 n
0000000056 00000 n
0000000111 00000 n
0000000222 00000 n
trailer <</Size 5 /Root 1 0 R>>
startxref
292
%%EOF
"""

# Password protected minimal PDF
ENCRYPTED_PDF_BYTES = b"""%PDF-1.4
1 0 obj <</Type /Catalog /Pages 2 0 R>> endobj
2 0 obj <</Type /Pages /Kids [3 0 R] /Count 1>> endobj
3 0 obj <</Type /Page /Parent 2 0 R /Resources <<>> /MediaBox [0 0 612 792] /Contents 4 0 R>> endobj
4 0 obj <</Length 21>> stream
BT /F1 12 Tf ET
endstream
endobj
5 0 obj << /Filter /Standard /V 1 /R 2 /O (12345678901234567890123456789012) /U (12345678901234567890123456789012) /P -4 >> endobj
xref
0 6
0000000000 65535 f
0000000009 00000 n
0000000056 00000 n
0000000111 00000 n
0000000212 00000 n
0000000282 00000 n
trailer <</Size 6 /Root 1 0 R /Encrypt 5 0 R>>
startxref
420
%%EOF
"""

def generate():
    os.makedirs("test-fixtures", exist_ok=True)
    
    # 1. Standard PDF
    with open("test-fixtures/standard.pdf", "wb") as f:
        f.write(MINIMAL_PDF_BYTES)
        
    # 2. Chinese filename PDF
    with open("test-fixtures/中文名称资料.pdf", "wb") as f:
        f.write(MINIMAL_PDF_BYTES)
        
    # 3. Path with spaces PDF
    with open("test-fixtures/path with spaces.pdf", "wb") as f:
        f.write(MINIMAL_PDF_BYTES)
        
    # 4. Chinese directory
    os.makedirs("test-fixtures/中文目录", exist_ok=True)
    with open("test-fixtures/中文目录/doc.pdf", "wb") as f:
        f.write(MINIMAL_PDF_BYTES)
        
    # 5. Invalid / Truncated PDF
    with open("test-fixtures/invalid.pdf", "wb") as f:
        f.write(b"NOT_A_PDF_FILE_HEADER_TRUNCATED")

    # 6. Rotated 90 PDF
    with open("test-fixtures/rotated_90.pdf", "wb") as f:
        f.write(ROTATED_PDF_BYTES)

    # 7. Non-zero origin PDF
    with open("test-fixtures/non_zero_origin.pdf", "wb") as f:
        f.write(NONZERO_PDF_BYTES)

    # 8. Password protected PDF
    with open("test-fixtures/password_protected.pdf", "wb") as f:
        f.write(ENCRYPTED_PDF_BYTES)

    # 9. Large PDF (>50MB)
    with open("test-fixtures/large_50mb.pdf", "wb") as f:
        f.write(MINIMAL_PDF_BYTES)
        padding = b"\n% " + b"x" * (52 * 1024 * 1024) + b"\n"
        f.write(padding)
        
    print("Test fixtures generated successfully inside 'test-fixtures/' directory.")

if __name__ == "__main__":
    generate()

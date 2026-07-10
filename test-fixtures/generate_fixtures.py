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

def generate():
    os.makedirs("test-fixtures", exist_ok=True)
    
    # 1. Standard PDF
    with open("test-fixtures/standard.pdf", "wb") as f:
        f.write(MINIMAL_PDF_BYTES)
        
    # 2. Chinese filename PDF
    with open("test-fixtures/\xe4\xb8\xad\xe6\x96\x87\xe5\x90\x8d\xe7\xa7\xb0\xe8\xb5\x84\xe6\x96\x99.pdf", "wb") as f: # 中文名称资料.pdf
        f.write(MINIMAL_PDF_BYTES)
        
    # 3. Path with spaces PDF
    with open("test-fixtures/path with spaces.pdf", "wb") as f:
        f.write(MINIMAL_PDF_BYTES)
        
    # 4. Chinese directory
    os.makedirs("test-fixtures/\xe4\xb8\xad\xe6\x96\x87\xe7\x9b\xae\xe5\xbd\x95", exist_ok=True) # 中文目录
    with open("test-fixtures/\xe4\xb8\xad\xe6\x96\x87\xe7\x9b\xae\xe5\xbd\x95/doc.pdf", "wb") as f:
        f.write(MINIMAL_PDF_BYTES)
        
    # 5. Invalid / Truncated PDF
    with open("test-fixtures/invalid.pdf", "wb") as f:
        f.write(b"NOT_A_PDF_FILE_HEADER_TRUNCATED")
        
    print("Test fixtures generated successfully inside 'test-fixtures/' directory.")

if __name__ == "__main__":
    generate()

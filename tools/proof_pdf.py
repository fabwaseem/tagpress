# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

"""PDF checks with MuPDF: render pages, or measure where labels landed on a sheet."""
import json, sys, os
import pymupdf as mu

if sys.argv[1] == "render":
    os.makedirs(sys.argv[3], exist_ok=True)
    d = mu.open(sys.argv[2])
    for i, p in enumerate(d):
        p.get_pixmap(dpi=300, colorspace=mu.csGRAY).save(f"{sys.argv[3]}/{i}.png")
elif sys.argv[1] == "pages":
    d = mu.open(sys.argv[2])
    for i, p in enumerate(d):
        p.get_pixmap(dpi=300, colorspace=mu.csGRAY).save(f"{sys.argv[3]}/{i}.png")
    print(json.dumps([[round(p.rect.width * 25.4 / 72, 3), round(p.rect.height * 25.4 / 72, 3)] for p in d]))
elif sys.argv[1] == "printed":
    # Pages that went through Windows and Microsoft Print to PDF: find the printed frame of every label.
    DPI = 1200
    for job in json.load(open(f"{sys.argv[2]}/printed.json")):
        p = mu.open(f"{sys.argv[2]}/{job['file']}")[0]
        mm, k = 25.4 / 72, DPI / 25.4
        page = max(abs(p.rect.width * mm - job["page"][0]), abs(p.rect.height * mm - job["page"][1]))
        pix = p.get_pixmap(dpi=DPI, colorspace=mu.csGRAY)
        a = memoryview(pix.samples)
        dark = lambda x, y: 0 <= x < pix.width and 0 <= y < pix.height and a[y * pix.stride + x] < 128

        def edge(at, across, vertical):
            """Outer side of the frame line nearest to `at`, looking along one line of dots."""
            lo, hi = round((at - 0.6) * k), round((at + 0.6) * k)
            hits = [i for i in range(lo, hi) if (dark(i, across) if vertical else dark(across, i))]
            a, b = hits[0] / k, (hits[-1] + 1) / k
            # Labels without a gap share the edge: two frame lines touch there, and it lies between them.
            return ((a + b) / 2,) * 2 if b - a > 0.4 else (a, b)

        worst = 0.0
        for x, y in job["at"]:
            w, h = job["w"], job["h"]
            # A quarter of the way along, clear of the ruler marks.
            row, col = round((y + h * 0.8) * k), round((x + w * 0.8) * k)
            l, r = edge(x, row, True), edge(x + w, row, True)
            t, b = edge(y, col, False), edge(y + h, col, False)
            worst = max(worst, abs(l[0] - x), abs(r[1] - x - w), abs(t[0] - y), abs(b[1] - y - h))
        print(f"{job['file']}: {len(job['at'])} printed labels, page within {page:.3f} mm, largest edge error {worst:.3f} mm")
        assert worst < 0.1 and page < 0.2
else:
    worst = 0.0
    n = 0
    for job in json.load(open(f"{sys.argv[2]}/sheets.json")):
        p = mu.open(f"{sys.argv[2]}/{job['file']}")[0]
        mm = 25.4 / 72
        assert abs(p.rect.width * mm - job["page"][0]) < 0.01 and abs(p.rect.height * mm - job["page"][1]) < 0.01, p.rect
        boxes = sorted((round(r["rect"].y0, 2), r["rect"]) for r in p.get_drawings() if r["type"] == "f")
        assert len(boxes) == len(job["at"]), (len(boxes), len(job["at"]))
        want = sorted(job["at"], key=lambda a: (a[1], a[0]))
        got = sorted((b for _, b in boxes), key=lambda r: (round(r.y0, 1), r.x0))
        for r, (x, y) in zip(got, want):
            w, h = job["size"]
            worst = max(worst, *(abs(a * mm - b) for a, b in zip((r.x0, r.y0, r.x1, r.y1), (x, y, x + w, y + h))))
            n += 1
    print(f"{n} labels on 3 sheets, largest error {worst:.4f} mm")
    assert worst < 0.02

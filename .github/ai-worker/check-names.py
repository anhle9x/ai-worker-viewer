#!/usr/bin/env python3
"""Fail a build when the original project's name reaches a user's computer.

    python3 .github/ai-worker/check-names.py <folder or file> ...

It looks at what is installed: the app bundle on macOS; on Windows the program folder and the tables
of the .msi, exported to text. Three checks:
  1. no file or folder name carries one of the names below;
  2. no text file (settings, plist, json, msi tables...) carries one;
  3. in a program file, each string that carries one is on the list in names-allow.txt. The list
     holds the internal names that stay so the code still merges with the original project
     (module paths, setting keys): the user never sees them. A string not on the list fails the
     build and is printed, so someone decides: rename it in the code, or add it to the list.
The licence and the "modified version of" notice are not checked: they must stay.

Làm hỏng bản dựng khi tên của dự án gốc tới được máy người dùng.
Script xem những gì được cài: gói app trên macOS; trên Windows là thư mục chương trình và các bảng của
file .msi đã xuất ra chữ. Ba phép kiểm:
  1. không tên file hay thư mục nào mang một trong các tên dưới đây;
  2. không file chữ nào (cấu hình, plist, json, bảng msi...) mang chúng;
  3. trong file chương trình, mỗi chuỗi mang chúng phải có trong danh sách names-allow.txt. Danh sách
     giữ các tên nội bộ được để nguyên cho mã còn ghép được với dự án gốc (đường dẫn module, khoá
     cấu hình): người dùng không bao giờ thấy. Chuỗi không có trong danh sách làm hỏng bản dựng và
     được in ra, để có người quyết: đổi tên trong mã, hay thêm vào danh sách.
Giấy phép và dòng "bản sửa đổi của" không bị kiểm: chúng phải được giữ.
"""
import os
import re
import sys

NAMES = re.compile(rb"rustdesk|carriez", re.IGNORECASE)
# a string in a program: printable ASCII, or the same as UTF-16LE (Windows resources and Win32 text)
# một chuỗi trong chương trình: ký tự ASCII in được, hoặc như vậy ở dạng UTF-16LE (tài nguyên và chữ Win32 của Windows)
ASCII_RUN = re.compile(rb"[\x20-\x7e]{4,}")
UTF16_RUN = re.compile(rb"(?:[\x20-\x7e]\x00){4,}")
# the part of a string around a name, up to the nearest character that cannot be in a path or a key
# phần của chuỗi quanh một tên, tới ký tự gần nhất không thể nằm trong đường dẫn hay khoá
TOKEN = re.compile(rb"[A-Za-z0-9_./@:\-\\]*(?:rustdesk|carriez)[A-Za-z0-9_./@:\-\\]*", re.IGNORECASE)
HERE = os.path.dirname(os.path.abspath(__file__))
SKIP_TEXT = {"LICENCE", "LICENSE", "LICENSE.txt", "LICENCE.txt"}


def allowed_patterns():
    # a line is matched against the name and the characters around it (one string, up to a space); a line starting with
    # "string: " is matched against the whole string instead, for a name that a space cuts off from what makes it internal
    # một dòng được so với tên cùng các ký tự quanh nó (một chuỗi, tới dấu cách); dòng bắt đầu bằng "string: " được so với cả
    # chuỗi, cho tên mà dấu cách tách khỏi phần cho thấy nó là nội bộ
    tokens, strings = [], []
    with open(os.path.join(HERE, "names-allow.txt"), encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            if line.startswith("string: "):
                strings.append(re.compile(line[len("string: "):].encode()))
            else:
                tokens.append(re.compile(line.encode()))
    return tokens, strings


def is_text(data):
    head = data[:8192]
    if b"\x00" in head:
        return False
    try:
        head.decode("utf-8")
        return True
    except UnicodeDecodeError:
        return False


def files(roots):
    for root in roots:
        if os.path.isfile(root):
            yield root, os.path.basename(root)
            continue
        for d, dirs, names in os.walk(root):
            for n in dirs + names:
                yield os.path.join(d, n), os.path.relpath(os.path.join(d, n), root)


def main(roots):
    # a Windows console writes cp1252 and stops at the first Vietnamese letter: write UTF-8 everywhere
    # cửa sổ lệnh Windows ghi cp1252 và dừng ở chữ tiếng Việt đầu tiên: ghi UTF-8 ở mọi nơi
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    allow, allow_strings = allowed_patterns()
    problems, unknown = [], {}
    seen_allowed = 0
    for path, rel in files(roots):
        if NAMES.search(os.path.basename(path).encode()):
            problems.append(f"name: {rel}")
        if not os.path.isfile(path) or os.path.islink(path):
            continue
        if os.path.basename(path) in SKIP_TEXT:
            continue
        with open(path, "rb") as f:
            data = f.read()
        if not NAMES.search(data) and not NAMES.search(data.replace(b"\x00", b"")):
            continue
        if is_text(data):
            for n, line in enumerate(data.decode("utf-8", "replace").splitlines(), 1):
                if NAMES.search(line.encode()):
                    problems.append(f"text: {rel}:{n}: {line.strip()[:160]}")
            continue
        runs = [m.group() for m in ASCII_RUN.finditer(data)]
        runs += [m.group().replace(b"\x00", b"") for m in UTF16_RUN.finditer(data)]
        for run in runs:
            for p in allow_strings:
                run, n = p.subn(b" ", run)
                seen_allowed += n
            for t in TOKEN.finditer(run):
                token = t.group()
                # a UTF-16 run can start one byte early and take the last letter of the string before it
                # một đoạn UTF-16 có thể bắt đầu sớm một byte và dính chữ cuối của chuỗi đứng trước
                if any(p.fullmatch(token) or p.fullmatch(token[1:]) for p in allow):
                    seen_allowed += 1
                    continue
                unknown.setdefault(token.decode("ascii", "replace"), set()).add(rel)
    for token, where in sorted(unknown.items()):
        problems.append(f"string: {token}   in {', '.join(sorted(where))}")
    if problems:
        print("The original name reaches the user's computer here: / Tên gốc tới được máy người dùng ở đây:")
        for p in problems:
            print("  " + p)
        print(f"{len(problems)} found. Rename it in the code, or, for an internal name the user never sees, add it to "
              ".github/ai-worker/names-allow.txt. / Đổi tên trong mã, hoặc, với tên nội bộ người dùng không bao giờ "
              "thấy, thêm vào .github/ai-worker/names-allow.txt.")
        return 1
    print(f"Clean: no file name, text or unknown string carries the original name ({seen_allowed} internal strings on "
          "the list). / Sạch: không tên file, chữ hay chuỗi lạ nào mang tên gốc "
          f"({seen_allowed} chuỗi nội bộ có trong danh sách).")
    return 0


if __name__ == "__main__":
    if len(sys.argv) < 2:
        print(__doc__.strip().splitlines()[2])
        sys.exit(2)
    sys.exit(main(sys.argv[1:]))

import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')

SYMBOLS = [(1000, 'M'), (900, 'CM'), (500, 'D'), (400, 'CD'), (100, 'C'), (90, 'XC'),
           (50, 'L'), (40, 'XL'), (10, 'X'), (9, 'IX'), (5, 'V'), (4, 'IV'), (1, 'I')]


def to_roman(n):
    out = ''
    for value, symbol in SYMBOLS:
        while n >= value:
            out += symbol
            n -= value
    return out


# Every canonical numeral, so anything else (IIII, IC, VX) is rejected.
CANONICAL = {to_roman(n): n for n in range(1, 4000)}

status = 0
for number, line in enumerate(sys.stdin.buffer.read().decode('utf-8').split('\n'), 1):
    text = line.strip()
    if text == '':
        continue
    if text.isascii() and text.isdigit() and text[0] != '0' and int(text) <= 3999:
        print(to_roman(int(text)))
    elif text in CANONICAL:
        print(CANONICAL[text])
    else:
        print(f'line {number}: invalid', file=sys.stderr)
        status = 1
sys.exit(status)

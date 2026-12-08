import re
import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')


def lines_of(text):
    parts = text.split('\n')
    if parts[-1] == '':
        parts.pop()
    return parts


text = sys.stdin.buffer.read().decode('utf-8')

total = 0
for number, line in enumerate(lines_of(text), 1):
    if line.strip() == '':
        continue
    if not re.fullmatch(r' *-?[0-9]+ *', line):
        print(f'invalid line {number}', file=sys.stderr)
        sys.exit(1)
    total += int(line)
print(total)

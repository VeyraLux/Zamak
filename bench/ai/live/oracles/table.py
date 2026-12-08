import re
import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')
rows = []
lines = sys.stdin.buffer.read().decode('utf-8').split('\n')
if lines and lines[-1] == '':
    lines.pop()
for number, line in enumerate(lines, 1):
    if line.strip() == '':
        continue
    if '\t' not in line:
        print(f'line {number}: missing tab', file=sys.stderr)
        sys.exit(1)
    name, score = (part.strip() for part in line.split('\t', 1))
    if not re.fullmatch(r'-?[0-9]+', score):
        print(f'line {number}: bad score', file=sys.stderr)
        sys.exit(1)
    rows.append((name, score))
if rows:
    # Widths count Unicode code points, as len() does in Python.
    name_width = max(len(name) for name, _ in rows)
    score_width = max(len(score) for _, score in rows)
    for name, score in rows:
        print(f'{name.ljust(name_width)}  {score.rjust(score_width)}')

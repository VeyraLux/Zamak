import re
import sys
from datetime import date

sys.stdout.reconfigure(encoding='utf-8', newline='\n')

NAMES = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday']
PATTERN = re.compile(r'([0-9]{4})-([0-9]{2})-([0-9]{2})')


def parse(text):
    match = PATTERN.fullmatch(text)
    if not match:
        return None
    try:
        return date(int(match[1]), int(match[2]), int(match[3]))
    except ValueError:
        return None


for number, line in enumerate(sys.stdin.buffer.read().decode('utf-8').split('\n'), 1):
    fields = line.split()
    if not fields:
        continue
    dates = [parse(field) for field in fields] if len(fields) == 2 else [None]
    if None in dates:
        print(f'line {number}: invalid date', file=sys.stderr)
        sys.exit(1)
    first, second = dates
    print(f'{(second - first).days} {NAMES[second.weekday()]}')

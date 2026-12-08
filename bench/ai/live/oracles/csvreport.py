import csv
import io
import re
import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')


def fail(message):
    print(message, file=sys.stderr)
    sys.exit(1)


text = sys.stdin.buffer.read().decode('utf-8')
try:
    records = list(csv.reader(io.StringIO(text, newline=''), strict=True))
except csv.Error:
    fail('invalid csv')

header = records[0] if records else []
for column in ('category', 'amount'):
    if column not in header:
        fail(f'missing column: {column}')
category_at = header.index('category')
amount_at = header.index('amount')

totals = {}
for number, record in enumerate(records[1:], 1):
    if len(record) != len(header) or not re.fullmatch(r'-?[0-9]+', record[amount_at]):
        fail(f'record {number}: invalid')
    name = record[category_at]
    totals[name] = totals.get(name, 0) + int(record[amount_at])

for name in sorted(totals, key=lambda s: s.encode('utf-8')):
    print(f'{name}: {totals[name]}')
print(f'total: {sum(totals.values())}')

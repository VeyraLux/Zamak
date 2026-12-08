import json
import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')


def invalid():
    print('invalid input', file=sys.stderr)
    sys.exit(1)


try:
    items = json.loads(sys.stdin.buffer.read().decode('utf-8'))
except ValueError:
    invalid()
if not isinstance(items, list):
    invalid()
rows = []
for item in items:
    if not isinstance(item, dict):
        invalid()
    name, qty, price = item.get('name'), item.get('qty'), item.get('price')
    if not isinstance(name, str) or type(qty) is not int or type(price) not in (int, float):
        invalid()
    rows.append((name, qty * price))
rows.sort(key=lambda row: (-row[1], row[0]))
for name, value in rows:
    print(f'{name}: {value:.2f}')
print(f'total: {sum(value for _, value in rows):.2f}')

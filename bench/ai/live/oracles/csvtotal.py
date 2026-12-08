import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')


def lines_of(text):
    parts = text.split('\n')
    if parts[-1] == '':
        parts.pop()
    return parts


text = sys.stdin.buffer.read().decode('utf-8')

totals = {}
for line in lines_of(text)[1:]:
    if line.strip() == '':
        continue
    name, qty, price = line.split(',')
    totals[name] = totals.get(name, 0) + int(qty) * int(price)
for name, total in totals.items():
    print(name, total)
print('TOTAL', sum(totals.values()))

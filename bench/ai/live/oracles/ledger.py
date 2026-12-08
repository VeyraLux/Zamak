import re
import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')
balances = {}
lines = sys.stdin.buffer.read().decode('utf-8').split('\n')
if lines and lines[-1] == '':
    lines.pop()
for number, line in enumerate(lines, 1):
    if line.strip() == '':
        continue
    fields = [field.strip() for field in line.split(',')]
    match = re.fullmatch(r'(-?)([0-9]+)(?:\.([0-9]{1,2}))?', fields[1]) if len(fields) == 2 else None
    if not match or fields[0] == '':
        print(f'line {number}: invalid', file=sys.stderr)
        sys.exit(1)
    sign, whole, fraction = match.groups()
    cents = int(whole) * 100 + int((fraction or '').ljust(2, '0'))
    balances[fields[0]] = balances.get(fields[0], 0) + (-cents if sign else cents)


def money(cents):
    sign = '-' if cents < 0 else ''
    return f'{sign}{abs(cents) // 100}.{abs(cents) % 100:02d}'


for account in sorted(balances, key=lambda name: name.encode('utf-8')):
    print(f'{account}: {money(balances[account])}')
print(f'total: {money(sum(balances.values()))}')

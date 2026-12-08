import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')


def fail(message, code=1):
    print(message, file=sys.stderr)
    sys.exit(code)


if len(sys.argv) != 2:
    fail('usage: template FILE', 2)
try:
    with open(sys.argv[1], encoding='utf-8', newline='') as file:
        template = file.read()
except OSError:
    fail(f'cannot open {sys.argv[1]}')

values = {}
for number, line in enumerate(sys.stdin.buffer.read().decode('utf-8').split('\n'), 1):
    if line.strip() == '':
        continue
    name, equals, value = line.partition('=')
    if not equals or name == '':
        fail(f'line {number}: invalid')
    values[name] = value

# Scan once from left to right, so an inserted value is never scanned again.
out = []
start = 0
while True:
    open_at = template.find('{{', start)
    if open_at < 0:
        out.append(template[start:])
        break
    close_at = template.find('}}', open_at + 2)
    if close_at < 0:
        fail('unclosed placeholder')
    name = template[open_at + 2:close_at].strip()
    if name not in values:
        fail(f'unknown variable: {name}')
    out.append(template[start:open_at])
    out.append(values[name])
    start = close_at + 2

sys.stdout.write(''.join(out))

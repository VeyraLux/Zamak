import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')


def counts(data):
    return data.count(b'\n'), len(data.split()), len(data)


names = sys.argv[1:]
if not names:
    print('%d %d %d' % counts(sys.stdin.buffer.read()))
    sys.exit(0)
status = 0
total = [0, 0, 0]
for name in names:
    try:
        with open(name, 'rb') as file:
            data = file.read()
    except OSError:
        print(f'wc: {name}: cannot open', file=sys.stderr)
        status = 1
        continue
    numbers = counts(data)
    total = [a + b for a, b in zip(total, numbers)]
    print('%d %d %d %s' % (*numbers, name))
if len(names) > 1:
    print('%d %d %d total' % tuple(total))
sys.exit(status)

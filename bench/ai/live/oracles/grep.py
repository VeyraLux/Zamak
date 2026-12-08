import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')


def usage():
    print('usage: grep [-i] [-n] [-v] [-c] PATTERN [FILE...]', file=sys.stderr)
    sys.exit(2)


def ascii_lower(text):
    return ''.join(c.lower() if 'A' <= c <= 'Z' else c for c in text)


def lines_of(data):
    parts = data.decode('utf-8').split('\n')
    if parts[-1] == '':
        parts.pop()
    return parts


args = sys.argv[1:]
flags = set()
while args and args[0].startswith('-') and len(args[0]) > 1:
    arg = args.pop(0)
    if arg == '--':
        break
    for letter in arg[1:]:
        if letter not in 'invc':
            usage()
        flags.add(letter)
if not args:
    usage()
pattern, names = args[0], args[1:]
needle = ascii_lower(pattern) if 'i' in flags else pattern


def search(name, data):
    prefix = f'{name}:' if len(names) > 1 else ''
    count = 0
    for number, line in enumerate(lines_of(data), 1):
        hay = ascii_lower(line) if 'i' in flags else line
        if (needle in hay) != ('v' in flags):
            count += 1
            if 'c' not in flags:
                print(prefix + (f'{number}:' if 'n' in flags else '') + line)
    if 'c' in flags:
        print(f'{prefix}{count}')
    return count


selected = 0
error = False
if not names:
    selected += search(None, sys.stdin.buffer.read())
for name in names:
    try:
        with open(name, 'rb') as file:
            data = file.read()
    except OSError:
        print(f'grep: {name}: cannot open', file=sys.stderr)
        error = True
        continue
    selected += search(name, data)

sys.exit(2 if error else 0 if selected else 1)

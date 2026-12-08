import sys

sys.stdout.reconfigure(encoding='utf-8', newline='\n')

if len(sys.argv) != 2:
    print('usage: hexdump FILE', file=sys.stderr)
    sys.exit(2)
try:
    with open(sys.argv[1], 'rb') as file:
        data = file.read()
except OSError:
    print(f'hexdump: {sys.argv[1]}: cannot open', file=sys.stderr)
    sys.exit(1)

for offset in range(0, len(data), 16):
    chunk = data[offset:offset + 16]
    left = ' '.join(f'{b:02x}' for b in chunk[:8])
    right = ' '.join(f'{b:02x}' for b in chunk[8:])
    text = ''.join(chr(b) if 32 <= b <= 126 else '.' for b in chunk)
    print(f'{offset:08x}  {left:<23}  {right:<23}  |{text}|')
print(f'{len(data):08x}')

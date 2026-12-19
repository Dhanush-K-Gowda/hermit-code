import subprocess, tempfile, os
with tempfile.NamedTemporaryFile('w', suffix='.txt', delete=False) as f:
    f.write('Apple banana apple Banana apple cherry banana')
    path=f.name
out=subprocess.check_output(['python3','wordfreq.py',path,'--top','2'],text=True)
assert out.strip().splitlines()==['apple 3','banana 3'], out
out=subprocess.check_output(['python3','wordfreq.py',path],text=True)
assert out.strip().splitlines()[-1]=='cherry 1', out
print('ok')

import subprocess, json
inp=json.dumps([{'category':'food','amount':10.5},{'category':'travel','amount':100},{'category':'food','amount':0.25}])
out=subprocess.check_output(['python3','transform.py'],input=inp,text=True)
assert json.loads(out)=={'food':10.75,'travel':100.0}, out
assert list(json.loads(out))==['food','travel']
out=subprocess.check_output(['python3','transform.py'],input='[]',text=True)
assert json.loads(out)=={}
print('ok')

# every startup mark, median over N launches, builds alternating
import sys,importlib.util,pathlib,statistics,subprocess
sys.path.insert(0,str(pathlib.Path(__file__).parent))
import trace_report
marks={}
label=None
orig=trace_report.launch_sample
def grab(text,start):
    d=marks.setdefault(CUR[0],{})
    for l in text.splitlines():
        a,b=l.split(' '); d.setdefault(a,[]).append((int(b)-start)/1000)
    return orig(text,start)
trace_report.launch_sample=grab
CUR=['']
import trace
o=trace.run_one
def run_one(bench,binary,lab,*a):
    CUR[0]=lab; return o(bench,binary,lab,*a)
trace.run_one=run_one
sys.argv=['trace.py']+sys.argv[1:]
try: trace.main()
except SystemExit as e: print('exit',e.code)
labs=list(marks); keys=sorted({k for m in marks.values() for k in m},key=lambda k:statistics.median(marks[labs[0]].get(k,[1e9])))
print('mark'.ljust(24),*[l.rjust(18) for l in labs])
for k in keys: print(k.ljust(24),*[(f"{statistics.median(marks[l][k]):7.1f} ({min(marks[l][k]):.0f}-{max(marks[l][k]):.0f})" if k in marks[l] else '-').rjust(18) for l in labs])

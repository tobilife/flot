import subprocess, json
O='/home/tobilife/flotjobs/oss'
LANGS = {
 'rust':   [('uuid-rs-uuid','origin/main',['src/*.rs','src/**/*.rs']),('semver','origin/master',['src/*.rs','src/**/*.rs']),('seanmonstar-httparse','origin/master',['src/*.rs','src/**/*.rs'])],
 'python': [('humanize','origin/main',['src/*.py','src/**/*.py']),('itsdangerous','origin/main',['src/*.py','src/**/*.py'])],
 'js':     [('ufo','origin/main',['src/*.ts','src/**/*.ts'])],
 'go':     [('mm-semver','origin/master',['*.go']),('uuid','origin/master',['*.go'])],
 'java':   [('commons-cli','origin/master',['src/main/java'])],
}
EXCL=[':!*_test.go',':!*test*',':!*Test*',':!*bench*']
PER=20
out=[]
for lang, repos in LANGS.items():
    lists=[]
    for repo, ref, pats in repos:
        cs=subprocess.run(['git','-C',f'{O}/{repo}','log','--first-parent','--format=%H %cs',ref,'--']+pats+EXCL,capture_output=True,text=True,check=True).stdout.split('\n')
        lists.append([(repo,)+tuple(c.split()) for c in cs if c])
    picked=[]; i=0
    while len(picked)<PER and any(i<len(l) for l in lists):
        for l in lists:
            if i<len(l) and len(picked)<PER: picked.append(l[i])
        i+=1
    for repo,sha,date in picked: out.append({'lang':lang,'repo':repo,'commit':sha,'date':date})
json.dump(out,open('sample.json','w'),indent=1)
from collections import Counter
print(Counter((o['lang'],o['repo']) for o in out))

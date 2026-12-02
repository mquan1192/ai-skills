#!/usr/bin/env python3
"""Check explicitly configured semantic sRGB pairs/composites. Python standard library."""
import argparse,hashlib,json,re,sys
from pathlib import Path
from datetime import datetime,timezone

def color(value):
    if not isinstance(value,str) or not re.fullmatch(r'#[0-9a-fA-F]{6}',value):
        raise ValueError('Expected #RRGGBB color, got '+repr(value))
    return [int(value[i:i+2],16)/255 for i in (1,3,5)]

def luminance(rgb):
    return sum(w*(c/12.92 if c<=0.04045 else ((c+0.055)/1.055)**2.4) for w,c in zip((0.2126,0.7152,0.0722),rgb))

def ratio(first,second):
    lo,hi=sorted((luminance(first),luminance(second)))
    return (hi+0.05)/(lo+0.05)

def evaluate(data):
    if not isinstance(data,dict):raise ValueError('Input must be an object')
    if not isinstance(data.get('modes'),dict) or not data['modes']:
        raise ValueError('modes must be a nonempty object')
    if not data.get('checks') and not data.get('composites'):
        raise ValueError('At least one explicit check or composite is required')
    results=[];missing=[]
    for mode,roles in data['modes'].items():
        if not isinstance(roles,dict):raise ValueError('Each mode must map role names to colors')
        def resolve(key):
            if key.startswith('#'):return color(key)
            if key not in roles or roles[key] is None:
                raise KeyError(key)
            return color(roles[key])
        def absent(key,check):missing.append({'mode':mode,'check':check,'role':str(key)})
        for key in data.get('requiredRoles',[]):
            if key not in roles or roles[key] is None:absent(key,'required-role')
        for check in data.get('checks',[]):
            minimum=float(check['minimum'])
            if not 1<=minimum<=21:raise ValueError('minimum must be between 1 and 21')
            try:value=ratio(resolve(check['foreground']),resolve(check['background']))
            except KeyError as e:absent(e.args[0],check['id']);continue
            results.append({'mode':mode,'id':check['id'],'foreground':check['foreground'],'background':check['background'],'ratio':round(value,6),'minimum':minimum,'pass':value>=minimum})
        for comp in data.get('composites',[]):
            if not isinstance(comp.get('backdrops'),list) or not comp['backdrops'] or not isinstance(comp.get('foregrounds'),list) or not comp['foregrounds']:
                raise ValueError('Each composite needs nonempty backdrop and foreground lists')
            alpha=float(comp['alpha']);minimum=float(comp['minimum'])
            if not 0<=alpha<=1 or not 1<=minimum<=21:raise ValueError('Invalid alpha or minimum')
            try:surface=resolve(comp['surface'])
            except KeyError as e:absent(e.args[0],comp['id']);continue
            for backdrop in comp['backdrops']:
                try:back=resolve(backdrop)
                except KeyError as e:absent(e.args[0],comp['id']);continue
                composite=[alpha*f+(1-alpha)*b for f,b in zip(surface,back)]
                for fg in comp['foregrounds']:
                    try:value=ratio(resolve(fg),composite)
                    except KeyError as e:absent(e.args[0],comp['id']);continue
                    results.append({'mode':mode,'id':comp['id'],'foreground':fg,'background':{'surface':comp['surface'],'alpha':alpha,'backdrop':backdrop,'compositedRgb':composite},'ratio':round(value,6),'minimum':minimum,'pass':value>=minimum})
    failed=sum(not r['pass'] for r in results)
    return {'name':data.get('name'),'scope':data.get('scope','Specified modeled pairs only; no deployed UI claim'),'status':'FAIL' if failed else 'INCOMPLETE' if missing else 'PASS','publishEligibleUnderConfiguredGate':not failed and not missing,'computedChecks':len(results),'failedChecks':failed,'missing':missing,'results':results}

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('input',type=Path);p.add_argument('--output',type=Path);args=p.parse_args()
    raw=args.input.read_bytes();result=evaluate(json.loads(raw));result['inputSha256']=hashlib.sha256(raw).hexdigest();result['calculatedAtUTC']=datetime.now(timezone.utc).isoformat()
    payload=json.dumps(result,indent=2,ensure_ascii=False)+'\n'
    if args.output:args.output.write_text(payload,encoding='utf-8')
    else:print(payload,end='')
    return 1 if result['failedChecks'] else 2 if result['missing'] else 0

if __name__=='__main__':
    try:sys.exit(main())
    except (OSError,ValueError,KeyError,TypeError) as e:
        print('ERROR: '+str(e),file=sys.stderr);sys.exit(2)

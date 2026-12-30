import json,glob,copy
B='adapters/render-web/fixtures/'; C={}
for f in glob.glob(B+'cell-sets/*.json'): C.update(json.load(open(f))['cells'])
S={}
for f in glob.glob(B+'specs/*.json'):
    s=json.load(open(f)); C[s['cell']]={'spec':s,'model':json.load(open(f.replace('/specs/','/cells/')))}
safe=lambda n:n.replace('=','--').replace(':','@').replace('/','_')
def each(n,x=None,tag=''):
    c=C[n]
    for v in c['spec']['views']:
        m=copy.deepcopy(c['model'])
        if x: x(m)
        v=dict(v); v['input']={**c['spec'].get('input',{}),**v.get('input',{})}
        yield {'name':f"{tag}{safe(n)}@{v['width']}",'model':m,'view':v}
def el(m,i=None): r=m['components'][0]['root']; return r if i is None else r['children'][i]
def put(e,p,val):
    d=dict(m_from(e)); e['style']=[s for s in e['style'] if s['property']!=p]+[{'property':p,'value':val,'from':d}]
def m_from(e): return {'syntax':'inline','text':'control','location':e['location']}
px=lambda n:{'kind':'length','value':n,'unit':'px'}
def deep(m,f):
    def w(e):
        if e.get('kind')=='element': f(e)
        for c in e.get('children',[]): w(c)
    w(el(m))
def color(m): deep(m,lambda e:put(e,'color',{'kind':'color','value':'#2222ff'}))
def wide(m):
    e=el(m,0); w=[s for s in e['style'] if s['property']=='width'][-1]['value']; w['value']+=2
def letter(m):
    s=json.dumps(m); assert 'Moon' in s; m.update(json.loads(s.replace('Moon','Mook')))
def move(n):
    def f(m):
        put(el(m,0),'position',{'kind':'keyword','value':'relative'}); put(el(m,0),'left',px(n))
    return f
def drop(m): el(m)['children']=[]
out=[e for n in json.load(open('tools/check/examples/trial-b/cells.json')) for e in each(n)]
R=lambda o:json.loads(json.dumps(o).replace('font-family: serif','font-family: Liberation Serif').replace('"value": "serif"','"value": "Liberation Serif"'))
json.dump(R(out),open('target/trial/cells.json','w'))
ctl=[]
for n,x,t in [('style.color=inherit',color,'color+'),('style.width=length:px',wide,'wide2+'),('style.height=max-content',letter,'letter+'),('style.borderWidth=length:rlh',move(2),'move2+'),('style.width=length:cqw',drop,'removed+'),('style.borderWidth=length:rlh',move(1),'move1+')]:
    ctl+=list(each(n,x,t))
json.dump(ctl,open('target/trial/controls.json','w')); print(len(out),len(ctl))

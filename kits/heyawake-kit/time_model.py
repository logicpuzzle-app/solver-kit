#!/usr/bin/env python3
"""解答時間のコメントから、問題ごとの「標準的な解き手の時間」を作る。

usage: python3 time_model.py <コメントの JSON Lines> <出力 TSV>

入力は 1 行 1 件の JSON で、`prob`(問題 id)・`user`(書いた人)・`author`(作者)・
`c`(コメントの先頭)。puzsq の DB から「時間で始まるコメント」を読み出したもの。
作者自身のコメントと、同じ人の 2 件目以降は使わない。

log(秒) = 問題の項 + 解き手の項 を、外れ値に強い形(Huber)で交互に当てはめる。
解き手の項は 5 件以上書いた人だけに付け、件数で重みをつけた中央が 0 になるよう寄せる。
出力の `logt` は問題の項で、`exp` すると標準的な解き手の秒数になる。
"""
import json,re,unicodedata,collections,math,statistics,sys
raw=[json.loads(l) for l in open(sys.argv[1],encoding="utf-8") if l.startswith('{')]
obs=[]
for r in raw:
    if r['user']==r['author']: continue
    t=unicodedata.normalize('NFKC',r['c']).strip()
    m=re.match(r'(\d{1,3}):(\d{2})(?::(\d{2}))?',t)
    a,b,c=m.groups()
    if int(b)>=60: continue
    sec=int(a)*3600+int(b)*60+int(c) if c else int(a)*60+int(b)
    if sec<3: continue
    obs.append((str(r['prob']),r['user'],math.log(sec)))
# 同じ人が同じ問題に複数書いていたら最初の 1 件
seen=set(); o2=[]
for p,u,y in obs:
    if (p,u) in seen: continue
    seen.add((p,u)); o2.append((p,u,y))
obs=o2
P=collections.defaultdict(list); U=collections.defaultdict(list)
for i,(p,u,y) in enumerate(obs): P[p].append(i); U[u].append(i)
a={p:0.0 for p in P}; b={u:0.0 for u in U}
def huber_mean(vals,k=0.7):
    m=statistics.median(vals)
    for _ in range(20):
        w=[1.0 if abs(v-m)<=k else k/abs(v-m) for v in vals]
        m2=sum(wi*v for wi,v in zip(w,vals))/sum(w)
        if abs(m2-m)<1e-9: break
        m=m2
    return m
for it in range(60):
    for p,idx in P.items(): a[p]=huber_mean([obs[i][2]-b[obs[i][1]] for i in idx])
    d=0
    for u,idx in U.items():
        if len(idx)<5: nb=0.0  # 少ない人は標準とみなす
        else: nb=huber_mean([obs[i][2]-a[obs[i][0]] for i in idx])
        d=max(d,abs(nb-b[u])); b[u]=nb
    # 解き手の項を、件数で重みづけした中央が 0 になるよう寄せる
    big=sorted(((len(idx),b[u]) for u,idx in U.items() if len(idx)>=5))
    tot=sum(n for n,_ in big); acc=0; med=0
    for n,v in sorted(big,key=lambda x:x[1]):
        acc+=n
        if acc>=tot/2: med=v; break
    for u in b:
        if len(U[u])>=5: b[u]-=med
    if d<1e-6: break
res=[obs[i][2]-a[obs[i][0]]-b[obs[i][1]] for i in range(len(obs))]
print('観測',len(obs),'問題',len(P),'解き手',len(U),'反復',it,'残差SD %.3f'%statistics.pstdev(res),'MAD %.3f'%statistics.median(abs(r) for r in res),file=sys.stderr)
print('解き手の項(件数の多い順):',[(len(U[u]),round(math.exp(b[u]),2)) for u in sorted(U,key=lambda u:-len(U[u]))[:12]],file=sys.stderr)
with open(sys.argv[2],"w") as f:
    f.write('id\tn\tlogt\traw_median\n')
    for p,idx in P.items():
        f.write('%s\t%d\t%.4f\t%.1f\n'%(p,len(idx),a[p],math.exp(statistics.median(obs[i][2] for i in idx))))

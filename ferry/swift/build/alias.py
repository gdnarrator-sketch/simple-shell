# The names that our stand-ins carry and the names that apps ask for, side by side: a type that the system's library
# has in itself is an addition from outside in ours, which writes its name differently.
import re,subprocess,sys,glob
lib,out,*tbd=sys.argv[1:]
TURN=(('_Arz','_Arg'),('Notificationz','Notifications'),('SpecialKez','SpecialKey'),('AsyncBytez','AsyncBytes'),('Invalidatinz','Invalidating'),('Invalidationz','Invalidations'),('Configuratioo','Configuration'),('LocalizationValuz','LocalizationValue'),('FormatStylf','FormatStyle'),('DirectoryHinz','DirectoryHint'),('Regiom','Region'),('LanguageCodf','LanguageCode'),('Languagf','Language'),('StandardComparatoz','StandardComparator'),('data_(','data('),('read_(','read('),('Foundatioz','Foundation'),('AppKiz','AppKit'),('DeveloperToolsSupporz','DeveloperToolsSupport'))
def dem(l): return subprocess.run(['xcrun','swift-demangle'],input='\n'.join(l),capture_output=True,text=True).stdout.split('\n')
def turn(s):
    for a,b in TURN: s=s.replace(a,b)
    return s
want=set()
import os
for t in filter(os.path.exists,tbd): want|=set(re.findall(r"_\$s[A-Za-z0-9_$]+",open(t,errors='ignore').read()))
want=sorted(want); by={}
def flat(s): return re.sub(r'\(extension in (Foundation|CoreGraphics|Dispatch|AppKit)\):','',s)
for m,d in zip(want,dem(want)): by.setdefault(flat(d),[]).append(m)
ours=[l for l in subprocess.run(['nm','-gUj',lib],capture_output=True,text=True).stdout.split() if l.startswith('_$s')]
have={turn(m) for m in ours}; n=0
with open(out,'w') as f:
    for m,d in zip(ours,dem(ours)):
        for w in by.get(flat(turn(d)),[]):
            if w not in have: have.add(w); f.write(f'{m} {w}\n'); n+=1
with open(out,'a') as f:
    for a,b in (('9LevelLike','13NSWindowLevel'),('10WeightLike','12NSFontWeight'),('11UrgencyLike','16NSLayoutPriority')):
        m=[x for x in ours if x.startswith('_$s6AppKiz'+a+'VSL') and x.endswith('Mc')]
        if m: f.write(f'{m[0]} _$sSo{b}aSL6AppKitMc\n'); print(m[0],b)
    for m in ours: # names are kept by what they share at the front, so those that only differ in the middle are written twice as well
        if turn(m)!=m and turn(m) in have: f.write(f'{m} {turn(m)}\n')
print('aliases',n,'of',len(ours),'names; wanted',len(want))

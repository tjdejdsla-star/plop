"""설치본 보호, 작업별 격리, 중복 인계와 이전 판 재사용을 검사한다."""
import os, sys, tempfile, subprocess
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import appcopy
with tempfile.TemporaryDirectory() as tmp:
    p=Path(tmp)
    os.environ["PLOP_FIXWS_ROOT"]=str(p/"boxes")
    appcopy._root=lambda:p
    base=appcopy._base("202612130158")
    base.mkdir(parents=True)
    (base.parent/"설치본.txt").write_text("202612130158")
    (base/"Source.swift").write_text("let x = 1\n")
    (base/"private.xcconfig").write_text("test")
    a,b=[appcopy.stage(tmp,n) for n in (1,2)]
    assert not (a/"private.xcconfig").exists() and appcopy.collect(tmp,1) is None
    (a/"Source.swift").write_text("let x = 2\n")
    (a/"Drop.metal").write_text("// new shader")
    patch=appcopy.collect(tmp,1)
    assert patch and appcopy.collect(tmp,1)==patch and appcopy.collect(tmp,2) is None
    assert (b/"Source.swift").read_bytes()==(base/"Source.swift").read_bytes()
    subprocess.run(["git","apply","--check",patch],check=True,cwd=base)
    doc=p/"플롭-1-앱고칠거리.md"
    assert doc.read_text().count("plop-app-copy")==1
    assert appcopy.stage(tmp,1)==a and "2" in (a/"Source.swift").read_text()
    print("isolated native handoff OK")

    live=p/'plop'
    live.mkdir()
    (live/'example.py').write_text('value = 1\n')
    box=appcopy.fixws
    work=Path(box.prepare(str(live),3))
    first=appcopy.stage(str(live),3)
    (first/'Source.swift').write_text('let x = 7\n')
    (work/'example.py').write_text('value = 2\n')
    before=appcopy.collect(str(live),3)
    (live/'example.py').write_text('value = 3\n')
    fresh,diff=box.rebase(str(live),3)
    assert (Path(fresh)/'example.py').read_text()=='value = 3\n'
    assert appcopy.collect(str(live),3)==before
    assert (appcopy.stage(str(live),3)/'Source.swift').read_text()=='let x = 7\n'
    print('server rebase preserves Swift changes and their original base')

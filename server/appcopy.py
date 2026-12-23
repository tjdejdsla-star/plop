"""설치한 Swift·Metal 코드에서 일별 수정본을 만든다. 서명 파일과 설치 명령은 사본에 넣지 않는다."""
from pathlib import Path
import difflib
import hashlib
import re
import shutil
import threading

import config
import fixws

_lock = threading.Lock()


def _root():
    return Path(config.work_dir()) / config.drafts()


def _base(version):
    if not re.fullmatch(r"[0-9]{12}", version):
        raise ValueError("잘못된 앱 기준판")
    return _root() / "플롭-2.0" / ("Apple-" + version)


def _files(source):
    return {p.relative_to(source) for p in source.rglob("*")
            if p.suffix in (".swift", ".metal") and p.is_file() and not p.is_symlink()
            and ".bak" not in p.name and ".build" not in p.parts and p.resolve().is_relative_to(source.resolve())}


def stage(here, jid):
    current = _root() / "플롭-2.0" / "설치본.txt"
    if not current.is_file():
        return None
    box = Path(fixws.box(here, jid))
    dest = box / "apple"
    marker = box / "apple-version"
    with _lock:
        if marker.is_file() and dest.is_dir():
            return dest
        import plopdelivery
        base = _base(current.read_text().strip())
        # 설치 기록은 그대로 두고, 새 일만 전송이 끝난 통합판의 소스에서 시작한다.
        version = plopdelivery.uploaded()
        if version and version > base.name[6:]:
            newer = _base(version)
            if not newer.is_symlink() and (newer / ".complete").is_file():
                base = newer
        if not base.is_dir() or dest.is_symlink() or dest.exists() or marker.is_symlink():
            return None
        for rel in _files(base):
            f = dest / rel
            f.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(base / rel, f)
        if not dest.is_dir():
            return None
        marker.write_text(base.name[6:])
    return dest


def collect(here, jid):
    """전담 채팅이 없어도 실제로 바뀐 줄과 기준판을 요청서 옆에 남긴다. 삭제는 자동 반영하지 않는다."""
    box = Path(fixws.box(here, jid))
    marker, src = box / "apple-version", box / "apple"
    if not marker.is_file() or not src.is_dir() or src.is_symlink():
        return None
    version = marker.read_text().strip()
    base = _base(version)
    if not base.is_dir():
        raise ValueError("앱 기준판을 찾을 수 없어요.")
    changed = []
    for name in sorted(_files(src)):
        if not re.fullmatch(r"[\w./ -]+", str(name)):
            raise ValueError("앱 파일 이름을 확인해 주세요.")
        old, new = base / name, src / name
        before = old.read_bytes() if old.is_file() else b""
        after = new.read_bytes()
        if before == after:
            continue
        for line in difflib.unified_diff(before.decode().splitlines(True), after.decode().splitlines(True),
                                         "a/"+str(name) if old.is_file() else "/dev/null", "b/"+str(name)):
            changed.append(line if line.endswith("\n") else line + "\n\\ No newline at end of file\n")
    if not changed:
        return None
    patch = "".join(changed).encode()
    digest = hashlib.sha256(patch).hexdigest()[:16]
    path = _root() / ("플롭-%d-앱-%s-%s.patch" % (jid, version, digest))
    if not path.exists():
        with path.open("xb") as f:
            f.write(patch)
    if path.is_symlink() or path.read_bytes() != patch:
        raise ValueError("앱 변경 파일이 달라졌어요.")
    doc = _root() / ("플롭-%d-앱고칠거리.md" % jid)
    if doc.is_symlink():
        raise ValueError("앱 요청서 경로를 확인해 주세요.")
    tag = "\n\n<!-- plop-app-copy -->"
    note = doc.read_text().split(tag)[0] if doc.exists() else "아이폰과 맥 앱을 수정했어요."
    body = note.rstrip() + tag + "\n기준판 %s에서 바꾼 코드를 %s에 저장했어요. 기기 설치는 아직 남아 있어요.\n" % (version, path.name)
    if not doc.exists() or body != doc.read_text():
        doc.write_text(body)
    return str(path)

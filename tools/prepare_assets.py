"""Prepare a local extracted Skate 3 disc without a scene editor."""
from pathlib import Path
import argparse,sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import hashlib
if not hasattr(hashlib, 'file_digest'):
    def _file_digest(fileobj, digest, /, *, _bufsize=2**18):
        h = hashlib.new(digest) if isinstance(digest, str) else digest()
        while True:
            chunk = fileobj.read(_bufsize)
            if not chunk:
                break
            h.update(chunk)
        return h
    hashlib.file_digest = _file_digest

from tools.asset_pipeline.install import install

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--game-root',type=Path,required=True)
    parser.add_argument('--output',type=Path,required=True)
    parser.add_argument('--game-exe',type=Path,required=True)
    parser.add_argument('--workers',type=int,default=None)
    args=parser.parse_args()
    install(None,args.output,args.game_exe.resolve(),lambda text:print(text,flush=True),args.game_root,workers=args.workers)

if __name__=='__main__':main()

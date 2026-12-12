"""Local Ed25519 key generation and release signing; never upload the private key."""
from pathlib import Path
import argparse, hashlib, os, re, shutil, subprocess, tempfile
ROOT=Path(__file__).resolve().parents[1]
PUB=ROOT/'assets/update-public-key.hex'
PRIVATE=Path.home()/'.zbrowser-signing'/'update-private.pem'
SPKI=bytes.fromhex('302a300506032b6570032100')

def openssl():
    candidates=[shutil.which('openssl')]
    if os.name=='nt':
        for env in ('ProgramFiles','ProgramFiles(x86)','LOCALAPPDATA'):
            base=os.environ.get(env)
            if base:
                for sub in ('Git/usr/bin/openssl.exe','Git/mingw64/bin/openssl.exe','Programs/Git/usr/bin/openssl.exe','OpenSSL-Win64/bin/openssl.exe'):
                    candidates.append(str(Path(base)/sub))
    for exe in candidates:
        if exe and Path(exe).is_file():
            info=subprocess.run([exe,'version'],capture_output=True,text=True)
            if info.returncode==0 and re.match(r'OpenSSL [3-9]\.',info.stdout):return exe
    raise SystemExit('OpenSSL 3 not found. Install OpenSSL 3 or Git for Windows and rerun.')

def run(exe,*args):subprocess.run([exe,*map(str,args)],check=True)
def public(exe,key):
    raw=subprocess.check_output([exe,'pkey','-in',str(key),'-pubout','-outform','DER'])
    if len(raw)!=44 or not raw.startswith(SPKI):raise SystemExit('Expected an Ed25519 private key.')
    return raw[len(SPKI):]
def read_public():
    text=PUB.read_text('ascii').strip()
    if not re.fullmatch('[0-9a-fA-F]{64}',text) or not any(bytes.fromhex(text)):raise SystemExit('Generate and commit the public key first.')
    return bytes.fromhex(text)
def generate(exe):
    # Never overwrite either half of an existing key pair. A lost key requires manual migration.
    old=PUB.read_text('ascii').strip() if PUB.exists() else ''
    if old:
        if not PRIVATE.is_file():raise SystemExit(f'Public key already set. Restore private backup at {PRIVATE}. Do not rotate casually.')
        if public(exe,PRIVATE)!=read_public():raise SystemExit('Private key does not match existing public key.')
        print('Existing key pair verified. No changes.');return
    PRIVATE.parent.mkdir(mode=0o700,parents=True,exist_ok=True)
    if not PRIVATE.exists():
        print(f'Creating encrypted private key at {PRIVATE}. Choose a strong passphrase; save a separate backup.',flush=True)
        with tempfile.TemporaryDirectory(dir=PRIVATE.parent) as td:
            tmp=Path(td)/'key.pem'
            run(exe,'genpkey','-algorithm','ED25519','-aes-256-cbc','-out',tmp)
            if PRIVATE.exists():raise SystemExit('Private key already exists.')
            # exclusive create, rather than silently overwrite
            with PRIVATE.open('xb') as f:f.write(tmp.read_bytes())
        if os.name!='nt':PRIVATE.chmod(0o600)
    key=public(exe,PRIVATE)
    PUB.write_text(key.hex()+'\n',encoding='ascii')
    print(f'Public key written to {PUB}. Commit only that public file. Rebuild Z Browser.')

def verify_manifest(folder):
    manifest=folder/'SHA256SUMS.txt'
    data=manifest.read_bytes()
    if len(data)>65536:raise SystemExit('Manifest too large.')
    # The release format contains exactly one portable ZIP entry.
    match=re.fullmatch(rb'([0-9a-fA-F]{64})[ \t]+\*?(ZBrowser-[0-9]+\.[0-9]+\.[0-9]+-windows-x64\.zip)\r?\n?',data)
    if not match:raise SystemExit('Unexpected SHA256SUMS.txt format.')
    name=match[2].decode('ascii');target=folder/name
    if not target.is_file():raise SystemExit(f'Missing {name}. Download ZIP and SHA256SUMS.txt together.')
    with target.open('rb') as f:actual=hashlib.file_digest(f,'sha256').hexdigest()
    if actual!=match[1].decode('ascii').lower():raise SystemExit('ZIP hash mismatch. Refusing to sign.')
    print(f'ZIP SHA-256 verified: {name}',flush=True)
    return manifest

def verify(exe,folder):
    manifest=verify_manifest(folder);sig=folder/'SHA256SUMS.sig'
    if sig.stat().st_size!=64:raise SystemExit('Expected a 64-byte Ed25519 signature.')
    with tempfile.TemporaryDirectory() as td:
        pub=Path(td)/'public.der';pub.write_bytes(SPKI+read_public())
        run(exe,'pkeyutl','-verify','-pubin','-keyform','DER','-inkey',pub,'-rawin','-in',manifest,'-sigfile',sig)

def sign(exe,folder):
    manifest=verify_manifest(folder)
    if not PRIVATE.is_file():raise SystemExit(f'Private key missing: {PRIVATE}')
    if public(exe,PRIVATE)!=read_public():raise SystemExit('Private key does not match the key embedded in Z Browser.')
    dest=folder/'SHA256SUMS.sig'
    if dest.exists():raise SystemExit('Signature already exists. Verify it; remove it only if intentionally re-signing a checked release.')
    with tempfile.TemporaryDirectory(dir=folder) as td:
        sig=Path(td)/'sig';pub=Path(td)/'public.der';pub.write_bytes(SPKI+read_public())
        run(exe,'pkeyutl','-sign','-inkey',PRIVATE,'-rawin','-in',manifest,'-out',sig)
        if sig.stat().st_size!=64:raise SystemExit('Unexpected signature length.')
        run(exe,'pkeyutl','-verify','-pubin','-keyform','DER','-inkey',pub,'-rawin','-in',manifest,'-sigfile',sig)
        with dest.open('xb') as f:f.write(sig.read_bytes())
    print(f'Signed successfully: {dest}. Attach it to the draft release before publishing.')

def main():
    parser=argparse.ArgumentParser();parser.add_argument('action',choices=['generate','sign','verify']);parser.add_argument('folder',nargs='?',type=Path,default=ROOT/'release-out');args=parser.parse_args();exe=openssl()
    if args.action=='generate':generate(exe)
    elif args.action=='sign':sign(exe,args.folder.resolve())
    else:verify(exe,args.folder.resolve())
if __name__=='__main__':main()

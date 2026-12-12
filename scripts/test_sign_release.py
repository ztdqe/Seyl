from pathlib import Path
import hashlib, tempfile, subprocess
import sign_release as tool

def main():
    exe=tool.openssl()
    with tempfile.TemporaryDirectory() as td:
        root=Path(td);tool.PRIVATE=root/'private.pem';tool.PUB=root/'public.hex'
        tool.run(exe,'genpkey','-algorithm','ED25519','-out',tool.PRIVATE)
        tool.PUB.write_text(tool.public(exe,tool.PRIVATE).hex()+'\n')
        artifact=root/'ZBrowser-0.3.14-windows-x64.zip';artifact.write_bytes(b'test artifact')
        manifest=root/'SHA256SUMS.txt';manifest.write_text(hashlib.sha256(artifact.read_bytes()).hexdigest()+'  '+artifact.name+'\n')
        tool.sign(exe,root);tool.verify(exe,root)
        sig=root/'SHA256SUMS.sig';data=sig.read_bytes();sig.write_bytes(bytes([data[0]^1])+data[1:]);
        try:tool.verify(exe,root)
        except subprocess.CalledProcessError:pass
        else:raise AssertionError('Modified signature accepted')
        sig.write_bytes(data);artifact.write_bytes(b'tampered')
        try:tool.verify(exe,root)
        except SystemExit:pass
        else:raise AssertionError('Modified ZIP accepted')
    print('Signing tests passed: sign, verify, tampered signature and ZIP rejected.')
if __name__=='__main__':main()

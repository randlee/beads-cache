from pathlib import Path
import os,shutil
root=Path.cwd();w=root/'.sc/judge-jev/author/REQ-BDC-1108/rewrite-branch-scopes';d=w/'doctor-root';p=d/'.sc/judge-jev';p.mkdir(parents=True,exist_ok=True)
shutil.copyfile(w/'definitions.ttl',p/'definitions.ttl');shutil.copyfile(w/'providers.ttl',p/'providers.definitions.ttl')
if not (d/'docs').exists(): (d/'docs').symlink_to(os.path.relpath(root/'docs',d),target_is_directory=True)
(p/'batches').mkdir(exist_ok=True)
shutil.copyfile(root/'.sc/judge-jev/batches/definition-rulings.json',p/'batches/definition-rulings.json')

from pathlib import Path
import numpy as np, nibabel as nib, h5py, json, base64, io
from PIL import Image
root=Path('target/mri')
centers=[[-10,-86,2],[10,-86,2],[-38,-20,58],[38,-24,58],[-50,-22,8],[50,-22,8],[-24,-20,-16],[24,-20,-16]]
profiles=[]
for i in range(123,128):
    def path(s):return next(root.glob(f'{i}_*{s}'))
    anat=nib.load(path('anat.nii.gz'))
    bold=nib.load(path('bold.nii.gz'))
    assert np.allclose(anat.affine,bold.affine)
    data=np.asarray(bold.dataobj)
    xyz=nib.affines.apply_affine(bold.affine,np.indices(data.shape[:3]).reshape(3,-1).T)
    signals=[]
    for c in centers:
        v=data.reshape(-1,168)[np.linalg.norm(xyz-c,axis=1)<=6]
        signals.append(v[v.std(axis=1)>0].mean(axis=0))
    with h5py.File(path('.mat')) as f:
        nuisance=np.array(f['R']).T
    X=np.column_stack([np.ones(168),np.arange(168),nuisance])
    y=np.array(signals).T
    residual=y-X@np.linalg.lstsq(X,y,rcond=None)[0]
    r=np.corrcoef(residual[11:].T)
    assert np.isfinite(r).all()
    a=np.asarray(anat.dataobj)
    images=[]
    for z in [17,26,29,54]:
        im=Image.fromarray(np.clip(np.rot90(a[:,:,z])* (255/np.percentile(a,99.9)),0,255).astype('uint8'))
        buf=io.BytesIO()
        im.save(buf,'PNG')
        images.append(base64.b64encode(buf.getvalue()).decode())
    profiles.append(dict(id=i,r=r.round(4).tolist(),images=images))
    print(i,r[0,1],r[2,3])
Path('brain-lab.html').write_text(Path('brain-template.html').read_text(encoding='utf8').replace('PROFILES',json.dumps(profiles)),encoding='utf8')

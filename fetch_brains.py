import subprocess,concurrent.futures,pathlib
def fetch(item):
 i,s=item
 p=f'sub-pixar{i}'
 f=pathlib.Path('target/mri')/f'{i}_{s}'
 if not f.exists():subprocess.run(['curl.exe','-fLsS','--retry','2','-o',str(f),f'https://s3.amazonaws.com/openneuro.org/ds000228/derivatives/fmriprep/{p}/{p}_{s}'],check=True)
 print(f,f.stat().st_size,flush=True)
with concurrent.futures.ThreadPoolExecutor(8) as pool:list(pool.map(fetch,[(i,s) for i in range(123,128) for s in ['normed_anat.nii.gz','task-pixar_run-001_ART_and_CompCor_nuisance_regressors.mat','task-pixar_run-001_swrf_bold.nii.gz']]))

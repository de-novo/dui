import json, sys
from pathlib import Path
root,app,mode,tag,edits,widths=sys.argv[1:]
config={"project":f"{root}/projects/{app}","binary":f"{root}/checkout/target/release/dui","widths":list(map(int,widths.split(','))),"edits":int(edits),"deadline":6000,"label":app+"-"+mode,"out":f"{root}/artifacts/{tag}/{app}-{mode}","home":f"{root}/home-{app}"}
if app=="admin": config.update(file="src/features/errors/forbidden.tsx",needle=">Access Forbidden<",display="Access Forbidden",screen="route:/403",mapArgs=["--entry","src/main.tsx"])
elif app=="store": config.update(file="features/users/users-page.tsx",needle='title="Users"',display="Users",screen="route:/users")
else:raise ValueError(app)
print(json.dumps(config))

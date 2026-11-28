from pathlib import Path
import sys
root=Path(sys.argv[1])
p=root/'apps/canvas/src/features/map/MobileScreenDeck.tsx'
s=p.read_text().replace('const MobileApproximateCard = memo(','''import {routeRenderKey} from "../model/hotReload";
const MobileApproximateCard = memo(''').replace('    before.screen === after.screen &&','''    before.screen === after.screen &&
    (before.model===after.model || (!!before.model && !!after.model && !!before.screen.component &&
      routeRenderKey(before.model,before.screen.component)===routeRenderKey(after.model,before.screen.component))) &&''')
p.write_text(s)

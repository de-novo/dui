import { Route, Routes } from "react-router";
import { router } from "./router";
import { Legacy } from "./pages/Legacy";
console.log(router);
export function App() {
  return (
    <Routes>
      <Route path="/legacy" element={<Legacy />} />
    </Routes>
  );
}

import { BrowserRouter, Route, Routes } from "react-router";
import { OrderCreate } from "./pages/OrderCreate";
import { OrderDetail } from "./pages/OrderDetail";
import { OrderEdit } from "./pages/OrderEdit";
import { OrderList } from "./pages/OrderList";
import { ReviewDetail } from "./pages/ReviewDetail";
import { ReviewList } from "./pages/ReviewList";
import { Segments } from "./pages/Segments";

type ResourceDeclaration = {
  name: string;
  list: unknown;
  detail: unknown;
  create?: unknown;
  edit?: unknown;
  detailPath?: unknown;
};

const resources: ResourceDeclaration[] = [
  {
    name: "orders",
    list: OrderList,
    detail: OrderDetail,
    create: OrderCreate,
    edit: OrderEdit,
  },
  {
    name: "reviews",
    list: ReviewList,
    detail: ReviewDetail,
    detailPath: { opaque: "detail-path" },
  },
];

function ResourceRoutes({ resource }: { resource: ResourceDeclaration }) {
  const List = resource.list as never;
  const Detail = resource.detail as never;
  const Create = resource.create as never;
  const Edit = resource.edit as never;
  return (
    <Routes>
      <Route index element={<List />} />
      {resource.create ? <Route path="create" element={<Create />} /> : null}
      <Route path={resource.detailPath ?? ":id"} element={<Detail />} />
      {resource.edit ? <Route path=":id/edit" element={<Edit />} /> : null}
    </Routes>
  );
}

export default function App() {
  return (
    <BrowserRouter>
      <Routes>
        <Route path="/segments" element={<Segments />} />
        {resources.map((resource) => (
          <Route
            key={resource.name}
            path={`${resource.name}/*`}
            element={<ResourceRoutes resource={resource} />}
          />
        ))}
      </Routes>
    </BrowserRouter>
  );
}

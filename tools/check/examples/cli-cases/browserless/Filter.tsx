import * as UI from "react";
import { Links } from "./Links";
declare var Router;
export class Filter extends UI.Component {
  componentDidMount() {
    const routes = Router({ "/one": selectOne, "/two": selectTwo });
    routes.init("/one");
  }
  render() {
    let menu;
    if (this.props.enabled) {
      menu = <Links title="One" />;
    }
    return <main>{menu}</main>;
  }
}

import { Component } from "react";
class Menu extends Component {
  render() {
    return (
      <nav>
        <a href="#/one">{this.props.title}</a>
        <a href="#/two">Two</a>
      </nav>
    );
  }
}
export { Menu as Links };

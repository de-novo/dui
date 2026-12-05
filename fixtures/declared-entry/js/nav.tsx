import * as React from "react";

export class FilterNav extends React.Component<{ current: string }> {
  public render() {
    return (
      <nav data-current={this.props.current}>
        <a href="#/">All</a>
        <a href="#/active">Active</a>
        <a href="#/completed">Completed</a>
      </nav>
    );
  }
}

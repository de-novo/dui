import * as React from "react";
import * as ReactDOM from "react-dom";

export class TaskItem extends React.Component<{ label: string; badgeTarget?: Element | null }> {
  public render() {
    const badge = this.props.badgeTarget
      ? ReactDOM.createPortal(<span>{this.props.label}</span>, this.props.badgeTarget)
      : null;
    return (
      <li>
        {this.props.label}
        {badge}
      </li>
    );
  }
}

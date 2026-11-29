declare const Router: (routes: Record<string, () => void>) => { init(route: string): void };
import * as React from "react";
import * as ReactDOM from "react-dom";
import { TaskItem } from "./item";
import { FilterNav } from "./nav";

class TaskBoard extends React.Component<{ title: string }, { view: string }> {
  constructor(props: { title: string }) {
    super(props);
    this.state = { view: "all" };
  }

  public selectView(view: string) {
    this.setState({ view });
  }

  public componentDidMount() {
    const router = Router({
      "/": () => this.selectView("all"),
      "/active": () => this.selectView("active"),
      "/completed": () => this.selectView("completed"),
    });
    router.init("/");
  }

  public render() {
    return (
      <main>
        <h1>{this.props.title}</h1>
        <ul>
          <TaskItem label="Ship entry resolution" />
        </ul>
        <FilterNav current={this.state.view} />
      </main>
    );
  }
}

function mount() {
  ReactDOM.render(<TaskBoard title="Tasks" />, document.getElementById("app"));
}

mount();

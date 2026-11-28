import { useMemo } from "react";

type Entry = { title: string };
type Field = { id: string; paint: (entry: Entry) => React.ReactNode };
type RowsProps = {
  entries: Entry[];
  fields: Field[];
  compact: (entry: Entry) => React.ReactNode;
};

function Rows({ entries, fields, compact }: RowsProps) {
  return (
    <main>
      <table>
        <tbody>
          {entries.map((entry) => (
            <tr key={entry.title}>
              {fields.map((field) => (
                <td key={field.id}>{field.paint(entry)}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
      <ul>
        {entries.map((entry) => (
          <li key={entry.title}>{compact(entry)}</li>
        ))}
      </ul>
    </main>
  );
}

function Collection({ prefix = "Inventory" }: { prefix?: string }) {
  const fields = useMemo(
    () => [
      {
        id: "label",
        paint: (record: Entry) => (
          <strong>
            {prefix} {record.title}
          </strong>
        ),
      },
    ],
    [prefix],
  );
  return (
    <Rows
      entries={[{ title: "Cedar" }, { title: "Quartz" }]}
      fields={fields}
      compact={(record: Entry) => (
        <em>
          {prefix} {record.title}
        </em>
      )}
    />
  );
}

export default function App() {
  return <Collection prefix="Stock" />;
}

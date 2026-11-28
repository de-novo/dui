function SubmitControl({
  children,
  stacked = false,
}: {
  children?: React.ReactNode;
  stacked?: boolean;
}) {
  const mark = <>{children}<small>!</small></>;
  const echo = <>{mark}</>;
  return <button type="submit">{stacked ? <strong>{mark}{echo}</strong> : mark}</button>;
}

export default function NoticePage() {
  return (
    <section>
      <SubmitControl>Send notice</SubmitControl>
      <SubmitControl stacked>Send notice</SubmitControl>
    </section>
  );
}

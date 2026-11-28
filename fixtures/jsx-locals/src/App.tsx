function SubmitControl({
  children,
  stacked = false,
}: {
  children?: React.ReactNode;
  stacked?: boolean;
}) {
  // The fragment and the button stay on one line so their text nodes stay
  // `children` plus `!`, matching the captured mounted buttons.
  // prettier-ignore
  const mark = <>{children}<small>!</small></>;
  const echo = <>{mark}</>;
  // prettier-ignore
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

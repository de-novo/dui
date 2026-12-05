import { needsReview } from 'outside-policy';

export default function Access({ record }: { record: object | null }) {
  const needsPrompt = record !== null && !needsReview(record);
  return <main>{needsPrompt ? <p>Review profile</p> : <form><label>Email address<input type="email" /></label><button type="submit">Continue</button></form>}</main>;
}

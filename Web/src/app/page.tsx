import { App } from "@/components/App";
import { DESCRIPTION } from "@/lib/site";

export default function Home() {
  return (
    <>
      <div className="sr-only">
        <h1>Corro</h1>
        <p>{DESCRIPTION}</p>
        <ul>
          <li>Compare grocery prices across Parma, SAS Market and Yerevan City</li>
          <li>Find the best place to exchange dollars, euros and roubles into Armenian dram</li>
          <li>Estimate taxi fares in Yerevan with live traffic</li>
          <li>Check a company in the Armenian State Register</li>
        </ul>
      </div>
      <App />
    </>
  );
}

import type { Metadata, Viewport } from "next";
import { Inter, JetBrains_Mono, Noto_Sans_Armenian } from "next/font/google";
import { DESCRIPTION, SHORT_DESCRIPTION, SITE_NAME, SITE_URL, TAGLINE } from "@/lib/site";
import "./globals.css";

const inter = Inter({ variable: "--font-inter", subsets: ["latin", "cyrillic"] });
const mono = JetBrains_Mono({ variable: "--font-jetbrains-mono", subsets: ["latin"] });
const armenian = Noto_Sans_Armenian({ variable: "--font-armenian", subsets: ["armenian"] });

export const metadata: Metadata = {
  metadataBase: new URL(SITE_URL),
  title: { default: SITE_NAME, template: `%s · ${SITE_NAME}` },
  description: DESCRIPTION,
  applicationName: SITE_NAME,
  category: "finance",
  keywords: ["Corro", "Armenia", "Yerevan", "grocery prices", "exchange rates", "AMD dram", "taxi price", "cost of living", "company check"],
  alternates: { canonical: "/" },
  openGraph: {
    type: "website",
    url: "/",
    siteName: SITE_NAME,
    title: `${SITE_NAME}: ${TAGLINE}`,
    description: SHORT_DESCRIPTION,
    locale: "en_US",
    alternateLocale: ["ru_RU", "hy_AM"],
  },
  twitter: { card: "summary_large_image", title: `${SITE_NAME}: ${TAGLINE}`, description: SHORT_DESCRIPTION },
  robots: { index: true, follow: true, googleBot: { index: true, follow: true, "max-image-preview": "large", "max-snippet": -1 } },
  formatDetection: { telephone: false, email: false, address: false },
};

export const viewport: Viewport = { themeColor: "#ffffff", colorScheme: "light", width: "device-width", initialScale: 1 };

const jsonLd = {
  "@context": "https://schema.org",
  "@type": "WebApplication",
  name: SITE_NAME,
  url: SITE_URL,
  description: DESCRIPTION,
  applicationCategory: "FinanceApplication",
  operatingSystem: "Web",
  inLanguage: ["en", "ru", "hy"],
  areaServed: { "@type": "Country", name: "Armenia" },
  offers: { "@type": "Offer", price: "0", priceCurrency: "AMD" },
  featureList: ["Grocery price comparison across Armenian stores", "Best exchange rates and exchange points", "Taxi fare estimates", "Company lookup in the State Register"],
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" data-theme="light" suppressHydrationWarning className={`${inter.variable} ${mono.variable} ${armenian.variable} h-full antialiased`}>
      <body className="h-full overflow-hidden">
        {children}
        <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: JSON.stringify(jsonLd).replace(/</g, "\\u003c") }} />
      </body>
    </html>
  );
}

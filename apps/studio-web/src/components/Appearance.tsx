import { AppearancePicker, Button, useTheme } from "@accord360/ui";
import { Monitor } from "lucide-react";
export function Appearance() {
  const { theme, setTheme } = useTheme();
  return (
    <div className="appearance">
      <AppearancePicker label="Appearance" aria-label="Appearance" />
      {theme !== "system" && (
        <Button
          size="sm"
          variant="ghost"
          title="Use system setting"
          aria-label="Use system setting"
          onClick={() => setTheme("system")}
        >
          <Monitor size={14} />
          <span>Use system setting</span>
        </Button>
      )}
    </div>
  );
}
